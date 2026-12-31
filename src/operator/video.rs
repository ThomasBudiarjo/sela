//! Operator side of video (M2-02/M2-03/M2-05 basic): the Media tab's Videos
//! list with poster thumbnails, video import, the pin checks a video cue
//! needs, and the Live pane's transport row.
//!
//! All file and FFmpeg work runs on `videos::Worker` (scan, import),
//! `videos::Thumbnailer` (posters) and `videos::Checker` (pin checks); the UI
//! thread only submits, polls and reads bounded caches. Thumbnails are the
//! lowest priority: the renderer decodes the live video in its own process,
//! and checks for the live slide are wanted ahead of the previewed one.
//!
//! EasyWorship references: EW8-OBS-019 (Media › Images, +), EW8-OBS-039
//! (Videos listed first, thumbnails named without extensions), SRC-10
//! (Repeating loops until stopped or something else goes live). Placement
//! of the Videos category in the Media tab, the transport row and its
//! labels are UNOBSERVED best guesses (docs/reference-observations.md,
//! "Video playback best guesses").
use super::controls::Look;
use super::slider::{Slider, SliderEvent};
use super::*;
use crate::ui::icons;
use sela::{
    background::{Aspect, VideoRef},
    collections::Shelf,
    media::backend::Availability,
    playback::{AudioState, Clip, MediaAction, MediaStatus, PlayState, clock_text},
    scene::VideoSource,
    videos::{self, Checked, Listed, Lru, Substitute, ThumbKey},
};

/// Pin checks remembered (live, preview and their neighbours).
const CHECKS: usize = 32;
/// How far an arrow key moves the position of a video, and its volume.
const SEEK_STEP: Duration = Duration::from_secs(5);
const VOLUME_STEP: u8 = 5;
/// A report this close to the place asked for is about being there.
const SEEK_NEAR: Duration = Duration::from_secs(1);
/// As long as the renderer tries to open a video elsewhere.
const SEEK_PATIENCE: Duration = Duration::from_secs(5);
/// The narrowest Live pane that has room for the volume slider.
const VOLUME_PANE_W: f32 = 290.;

/// The Media tab's category (EW8-OBS-019 Media › Images; the Videos
/// category's place is a best guess). Images stays the default so the tab
/// opens as before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Category {
    Videos,
    #[default]
    Images,
}

pub(crate) struct VideoState {
    pub(crate) category: Category,
    profile: Option<PathBuf>,
    /// Profiles opened earlier in this run (`profile::find_in`).
    visited: Vec<PathBuf>,
    pub(crate) worker: Option<videos::Worker>,
    pub(crate) listed: Vec<Listed>,
    scanned: bool,
    pub(crate) selected: Option<String>,
    thumbs: Option<videos::Thumbnailer>,
    /// Pictures of the Images list, which need no FFmpeg.
    image_thumbs: Option<videos::Thumbnailer>,
    /// Decoded posters (BGRA images for GPUI); `None` = could not be made.
    pub(crate) thumb_cache: Lru<ThumbKey, Option<Arc<gpui::RenderImage>>>,
    /// The list last handed to the thumbnailer, so an unchanged list is
    /// not re-sent every poll (the worker itself never repeats the poster
    /// it is making: the in-flight deduplication of M2-05).
    wanted_thumbs: Vec<ThumbKey>,
    pub(crate) checks: Option<videos::Checker>,
    pub(crate) checked: Lru<VideoRef, Checked>,
    wanted_checks: Vec<VideoRef>,
    /// When the newest cue was asked for (`send`, `refresh_live_request`):
    /// a video cue only uses a pin check whose read started since, so a
    /// file deleted or replaced after an earlier check is caught.
    pub(crate) cue_request: Instant,
    /// The request whose slide goes out without the video among its elements,
    /// since the renderer refused it with that.
    pub(crate) without_film: Option<u64>,
    pub(crate) refused_film: Option<RefusedFilm>,
    pub(crate) seek_track: gpui::ScrollHandle,
    /// Where the pointer holds the position slider; the video goes there once
    /// it is released, so the audience never sees the way.
    held: Option<f32>,
    /// The place last asked for, until the renderer reports being there.
    sought: Option<(Duration, Instant)>,
}

/// The video on a slide that was refused last. After two slides that went out
/// without it the item goes on that way at once, instead of waiting on every
/// slide of a theme that has it.
pub(crate) struct RefusedFilm {
    pub(crate) video: VideoRef,
    /// Those the renderer took without it, so it was the video.
    pub(crate) slides: u8,
    /// The request that says so for one more.
    pub(crate) retry: Option<u64>,
}

impl VideoState {
    pub(crate) fn start(profile: Option<PathBuf>, visited: Vec<PathBuf>) -> Self {
        let worker = profile
            .clone()
            .and_then(|profile| videos::Worker::start(profile).ok());
        let checks = profile
            .clone()
            .and_then(|profile| videos::Checker::checks(profile, visited.clone()).ok());
        let image_thumbs = profile
            .clone()
            .and_then(|profile| images::thumbnails(profile).ok());
        let mut state = Self {
            category: Category::default(),
            profile,
            visited,
            worker,
            listed: Vec::new(),
            scanned: false,
            selected: None,
            thumbs: None,
            image_thumbs,
            thumb_cache: Lru::new(videos::THUMB_BUDGET, videos::THUMB_ENTRIES),
            wanted_thumbs: Vec::new(),
            checks,
            checked: Lru::new(usize::MAX, CHECKS),
            wanted_checks: Vec::new(),
            cue_request: Instant::now(),
            without_film: None,
            refused_film: None,
            seek_track: gpui::ScrollHandle::new(),
            held: None,
            sought: None,
        };
        state.rescan();
        state
    }

    /// A video came back (relinked): pin checks and failed slide posters
    /// made while it was gone are dropped, so they are made again.
    pub(crate) fn forget_checks(&mut self) {
        self.checked.retain(|_| false);
        self.wanted_checks.clear();
        self.thumb_cache
            .retain_entries(|key, poster| !matches!(key, ThumbKey::Pinned(..)) || poster.is_some());
        self.wanted_thumbs.clear();
    }

    pub(crate) fn rescan(&mut self) {
        if let Some(worker) = &self.worker
            && worker.submit(videos::Job::Scan).is_ok()
        {
            self.scanned = true;
        }
    }

    /// A cached picture; `Lru::get` would reorder, a render only reads.
    pub(crate) fn picture(&self, key: &ThumbKey) -> Option<Arc<gpui::RenderImage>> {
        self.thumb_cache
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.clone())
    }

    /// Every cached poster image, to find the ones an update evicted.
    /// Slide posters made before a profile switch. Those of the other
    /// profile's Videos list are released.
    pub(crate) fn take_posters(
        &mut self,
        posters: Lru<ThumbKey, Option<Arc<gpui::RenderImage>>>,
        cx: &mut Context<Operator>,
    ) {
        self.thumb_cache = posters;
        let before = self.thumb_images();
        self.thumb_cache
            .retain_entries(|key, _| matches!(key, ThumbKey::Pinned(..)));
        release(before, &self.thumb_images(), cx);
    }

    /// None is kept; the caller releases them.
    pub(crate) fn take_pictures(&mut self) -> Vec<Arc<gpui::RenderImage>> {
        let before = self.thumb_images();
        self.thumb_cache.retain_entries(|_, _| false);
        self.wanted_thumbs.clear();
        before
    }

    fn thumb_images(&self) -> Vec<Arc<gpui::RenderImage>> {
        self.thumb_cache
            .iter()
            .filter_map(|(_, v)| v.clone())
            .collect()
    }
}

/// Releases the atlas sprites of posters no longer cached. Called outside
/// any window update, so `None` reaches every window.
fn release(
    before: Vec<Arc<gpui::RenderImage>>,
    after: &[Arc<gpui::RenderImage>],
    cx: &mut Context<Operator>,
) {
    for image in before {
        if !after.iter().any(|kept| Arc::ptr_eq(kept, &image)) {
            cx.drop_image(image, None);
        }
    }
}

/// The transport row's report: state, position and the sound note.
pub(crate) fn transport_line(status: Option<MediaStatus>) -> String {
    let state = match status.map(|s| s.state) {
        None | Some(PlayState::Primed) => t!(Msg::VideoStarting),
        Some(PlayState::Playing) => t!(Msg::VideoPlaying),
        Some(PlayState::Paused) => t!(Msg::VideoPaused),
        Some(PlayState::Ended) => t!(Msg::VideoEnded),
        Some(PlayState::Failed) => t!(Msg::VideoFailed),
    };
    match status {
        Some(status) => {
            let line = format!(
                "{state} · {}",
                position_text(status.position, status.duration)
            );
            match sound_text(status.audio) {
                Some(sound) => format!("{line} · {sound}"),
                None => line,
            }
        }
        None => state.to_owned(),
    }
}

/// The sound note of the transport row; nothing for a silent video.
fn sound_text(audio: AudioState) -> Option<&'static str> {
    match audio {
        AudioState::None => None,
        AudioState::Playing => Some(t!(Msg::VideoSoundOn)),
        AudioState::NoDevice => Some(t!(Msg::VideoSoundNoDevice)),
        AudioState::Failed => Some(t!(Msg::VideoSoundFailed)),
    }
}

/// `m:ss / m:ss` of a status, or just the position when the length is unknown.
fn position_text(position: Duration, duration: Option<Duration>) -> String {
    match duration {
        Some(duration) => format!("{} / {}", clock_text(position), clock_text(duration)),
        None => clock_text(position),
    }
}

/// The level after a volume slider was moved. Moving it asks to hear something.
pub(crate) fn moved(level: Level, event: SliderEvent) -> Option<Level> {
    let percent = match event {
        SliderEvent::Hold(share) => (share * 100.).round() as u8,
        SliderEvent::Release => return None,
        SliderEvent::Step(true) => (level.percent + VOLUME_STEP).min(100),
        SliderEvent::Step(false) => level.percent.saturating_sub(VOLUME_STEP),
        SliderEvent::Edge(end) => u8::from(end) * 100,
    };
    Some(Level {
        percent,
        muted: false,
    })
}

/// The videos a slide plays: its background, then the one among its elements.
pub(crate) fn videos_of(slide: &Slide) -> impl Iterator<Item = (&VideoRef, Aspect, bool, Clip)> {
    let shown = slide.background.iter().chain(slide.elements.film());
    shown.filter_map(|shown| match background::plan(Some(shown)) {
        Plan::Video(video, aspect, repeat, clip) => Some((video, aspect, repeat, clip)),
        _ => None,
    })
}

impl Operator {
    /// The video of the slide the renderer acknowledged. One that could not be
    /// played did not go out (a warning says so), so it has no transport.
    pub(crate) fn live_video(&self) -> Option<(VideoRef, Aspect, bool, Clip)> {
        let item = self.on_air.as_ref()?;
        let index = self.on_air_slide?;
        // Acknowledged, not requested: a refused video cue left the
        // previous scene on the audience, so it has no transport either.
        let LiveState::Confirmed(confirmed) = self.output.as_ref()?.live() else {
            return None;
        };
        if slides::slide_version(item.version, index) != Some(confirmed) {
            return None;
        }
        let sent = self.presented.filter(|sent| sent.slide == index)?;
        let slide = item.slides.get(index)?;
        // As `Videos::controlled` of the renderer, and only what the cue had.
        let shown = match sent {
            Presented {
                background: true, ..
            } => slide.background.as_ref(),
            Presented { film: true, .. } => slide.elements.film(),
            _ => None,
        };
        match background::plan(shown) {
            Plan::Video(video, aspect, repeat, clip) => Some((video.clone(), aspect, repeat, clip)),
            _ => None,
        }
    }

    /// The slide at `index` is on screen, and stays there, and the video among
    /// its elements played to the end.
    pub(crate) fn ended_on_air(&self, index: usize) -> bool {
        let same = self.live.as_ref().map(Item::projected);
        let status = self.output.as_ref().and_then(Supervisor::media_status);
        self.on_air_slide == Some(index)
            && self.requested_slide() == Some(index)
            && self
                .presented
                .is_some_and(|sent| sent.film && !sent.background)
            && same == self.on_air.as_ref().map(Item::projected)
            && self.live_video().is_some()
            && status.is_some_and(|status| status.state == PlayState::Ended)
    }

    /// `slide` is a video of its own, and the one on screen. The renderer keeps
    /// a video that two cues share running, but going live with this one again
    /// means playing it again (EW8-OBS-098).
    pub(crate) fn is_on_air_alone(&self, slide: &Slide) -> bool {
        slide.text.is_empty()
            && slide.elements.is_empty()
            && matches!(
                (background::plan(slide.background.as_ref()), self.live_video()),
                (Plan::Video(video, aspect, false, clip), Some((on_air, shape, false, played)))
                    if *video == on_air && aspect == shape && clip == played
            )
    }

    /// Video pins wanted soon, most urgent first: a deferred cue, the live
    /// slide, the previewed slide, then their neighbours.
    fn wanted_checks(&self) -> Vec<VideoRef> {
        let mut centers: Vec<(&Item, usize)> = Vec::new();
        if let Some(live) = &self.live {
            centers.extend(self.deferred_send.map(|d| (live, d.index)));
            centers.extend(self.live_slide.map(|index| (live, index)));
        }
        if let Some(preview) = &self.preview {
            centers.push((preview, self.preview_slide));
        }
        let mut wanted = Vec::new();
        for offset in [0, 1, -1] {
            for (item, index) in &centers {
                let near = item.neighbour(*index, offset);
                let Some(slide) = near.and_then(|i| item.slides.get(i)) else {
                    continue;
                };
                for (video, ..) in videos_of(slide) {
                    if !wanted.contains(video) {
                        wanted.push(video.clone());
                    }
                }
            }
        }
        wanted.truncate(CHECKS / 2);
        wanted
    }

    /// Posters wanted: the file whose properties are open and the previewed and
    /// live items' video tiles first, then the Media tab's while it is open.
    fn wanted_pictures(&self) -> Vec<ThumbKey> {
        let tile = super::preview_live::thumbnail_extent(self.slide_extent());
        let mut wanted = Vec::new();
        let edited = self.edited_media();
        let items = self.preview.iter().chain(self.live.iter());
        let slides = edited
            .iter()
            .chain(items.flat_map(|item| item.slides.iter()));
        let backgrounds = slides
            .filter_map(|slide| slide.background.as_ref())
            .chain(self.item_slides.pictures())
            .chain(self.schedule_check.backgrounds());
        for shown in backgrounds {
            if let Plan::Video(video, aspect, _, clip) = background::plan(Some(shown)) {
                let key = ThumbKey::Pinned(video.clone(), aspect, tile, clip.start);
                if !wanted.contains(&key) {
                    wanted.push(key);
                }
            }
        }
        wanted.extend(self.wanted_media_pictures());
        wanted
    }

    /// A slide tile's poster for a video background.
    pub(crate) fn video_tile(
        &self,
        video: &VideoRef,
        aspect: Aspect,
        start: u32,
    ) -> Option<Arc<gpui::RenderImage>> {
        let tile = super::preview_live::thumbnail_extent(self.slide_extent());
        let key = ThumbKey::Pinned(video.clone(), aspect, tile, start);
        let gone =
            |(checked, found): (&VideoRef, &Checked)| checked == video && found.result.is_err();
        if self.video.thumb_cache.contains(&key) || self.video.checked.iter().any(gone) {
            return self.video.picture(&key);
        }
        // Until then another moment of it, else the Media tab's picture, not a
        // moment of black.
        let another = self.video.thumb_cache.iter().filter_map(|(key, image)| {
            let ThumbKey::Pinned(pinned, shape, extent, _) = key else {
                return None;
            };
            let same = pinned == video && *shape == aspect && *extent == tile;
            image.clone().filter(|_| same)
        });
        if let Some(image) = another.last() {
            return Some(image);
        }
        let listed = self.video.listed.iter().find(|l| l.name == video.name)?;
        self.video.picture(&ThumbKey::File(listed.clone()))
    }

    /// The cue background for a video slide, black with the substitution
    /// warning when it cannot play (the image rule), or `None` while
    /// `video_source` is not known.
    pub(crate) fn video_background(
        &mut self,
        video: &VideoRef,
        aspect: Aspect,
        repeat: bool,
        clip: Clip,
    ) -> Option<(PreparedBackground, Option<String>)> {
        Some(match self.video_source(video, aspect, repeat, clip)? {
            Ok(source) => (
                PreparedBackground::Video {
                    version: videos::background_version(video, aspect, repeat, clip),
                    source,
                },
                None,
            ),
            Err(why) => (
                slides::color_background(background::BLACK),
                Some(why.warning(&video.name)),
            ),
        })
    }

    /// What the renderer plays for a video of a slide: the path once its pin was
    /// checked for this cue, or `None` while a check or the FFmpeg
    /// lookup is still running (the cue is deferred and retried when it
    /// lands). A check older than the cue request is never used: the file
    /// may have been deleted or replaced since, and the renderer opens it
    /// only when the cue arrives.
    pub(crate) fn video_source(
        &mut self,
        video: &VideoRef,
        aspect: Aspect,
        repeat: bool,
        clip: Clip,
    ) -> Option<Result<Arc<VideoSource>, Substitute>> {
        match self.media_backend.availability {
            Availability::Checking => return None,
            Availability::Unavailable(_) => return Some(Err(Substitute::Unavailable)),
            Availability::Ready(_) => {}
        }
        if self.profile.is_none() || self.video.checks.is_none() {
            return Some(Err(Substitute::Missing));
        }
        let cue_request = self.video.cue_request;
        match self.video.checked.get(video).cloned() {
            Some(checked) if checked.fresh_for(cue_request) => {
                let source = |path| {
                    Arc::new(VideoSource {
                        path,
                        aspect,
                        repeat,
                        clip,
                    })
                };
                Some(checked.result.map(source))
            }
            stale => {
                if stale.is_some() {
                    // Checked again for this cue: missing, so the next poll
                    // keeps wanting it until the fresh answer lands.
                    self.video.checked.retain(|checked| checked != video);
                }
                // This one first; the others follow on the next poll.
                if let Some(checks) = &self.video.checks {
                    let mut wanted = vec![video.clone()];
                    wanted.extend(self.wanted_checks().into_iter().filter(|v| v != video));
                    checks.want(wanted.clone());
                    self.video.wanted_checks = wanted;
                }
                None
            }
        }
    }

    /// The previewed slide's video substitution, once checked.
    pub(crate) fn preview_video_warning(&self) -> Option<String> {
        let slide = self.preview.as_ref()?.slides.get(self.preview_slide)?;
        let Plan::Video(video, ..) = background::plan(slide.background.as_ref()) else {
            return None;
        };
        match self.media_backend.availability {
            Availability::Unavailable(_) => {
                return Some(Substitute::Unavailable.warning(&video.name));
            }
            Availability::Checking => return None,
            Availability::Ready(_) => {}
        }
        self.video
            .checked
            .iter()
            .find(|(k, _)| *k == video)
            .and_then(|(_, v)| v.result.as_ref().err())
            .map(|why| why.warning(&video.name))
    }

    /// Worker, thumbnail and check replies, then the next wanted work.
    /// Returns true when something visible changed.
    pub(crate) fn poll_videos(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = self.follow_seek();
        let mut retry = false;
        for _ in 0..4 {
            let Some(reply) = self.video.worker.as_ref().and_then(videos::Worker::poll) else {
                break;
            };
            changed = true;
            match reply {
                Err(error) => {
                    self.video.worker = None;
                    if matches!(self.media_files.importing, Some(MediaFile::Video(_))) {
                        let message = error.message();
                        self.import_ended(Err((message.clone(), message)), Vec::new());
                    } else {
                        self.media_message = Some(error.message());
                    }
                    break;
                }
                Ok(videos::Reply::Videos(Ok(listed))) => {
                    if self
                        .video
                        .selected
                        .as_ref()
                        .is_some_and(|s| !listed.iter().any(|l| l.name == *s))
                    {
                        self.video.selected = None;
                    }
                    // Files that changed or left get new keys; their old
                    // posters go, and a missing video may be back.
                    let keep: Vec<Listed> = listed.clone();
                    let before = self.video.thumb_images();
                    self.video
                        .thumb_cache
                        .retain_entries(|key, poster| match key {
                            ThumbKey::File(file) => keep.contains(file),
                            // A slide poster that failed is tried again.
                            ThumbKey::Pinned(..) => poster.is_some(),
                            ThumbKey::Image(_) => true,
                        });
                    release(before, &self.video.thumb_images(), cx);
                    self.video.checked.retain(|_| false);
                    self.video.wanted_checks.clear();
                    self.video.refused_film = None;
                    self.video.listed = listed;
                    self.list_media();
                    self.forget_pictures();
                    retry = true;
                }
                Ok(videos::Reply::Videos(Err(error))) => {
                    self.media_message = Some(error.message());
                }
                Ok(videos::Reply::Imported(Ok(imported))) => {
                    let message = if imported.reused {
                        t!(Msg::VideoImportReused, name = videos::stem(&imported.name))
                    } else {
                        t!(Msg::VideoImported, name = videos::stem(&imported.name))
                    };
                    self.video.selected = Some(imported.name);
                    self.import_ended(Ok(message), Vec::new());
                }
                Ok(videos::Reply::Imported(Err(error))) => {
                    let reason = error.message();
                    let message = if error == videos::Error::Cancelled {
                        reason.clone()
                    } else {
                        t!(Msg::VideoImportFailed, error = reason)
                    };
                    self.import_ended(Err((reason, message)), Vec::new());
                }
                Ok(videos::Reply::Deleted(name, result)) => {
                    let result = result.map_err(|e| e.message());
                    self.media_deleted(&MediaFile::Video(name), result);
                }
            }
        }
        // Pin checks: the live cue may be waiting for one.
        for _ in 0..8 {
            let Some((video, result)) = self.video.checks.as_ref().and_then(|c| c.poll()) else {
                break;
            };
            changed = true;
            // A slide poster follows its pin: a picture of a file that is
            // gone or replaced goes, and one that failed is tried again
            // once the file checks out.
            let ok = result.result.is_ok();
            let before = self.video.thumb_images();
            self.video
                .thumb_cache
                .retain_entries(|key, poster| match key {
                    ThumbKey::Pinned(pinned, ..) if *pinned == video => poster.is_some() == ok,
                    _ => true,
                });
            release(before, &self.video.thumb_images(), cx);
            self.video.checked.insert(video, result, 0);
            retry = true;
        }
        if retry && self.deferred_send.is_some() {
            self.retry_deferred();
        }
        // Thumbnails start once FFmpeg is located.
        if self.video.thumbs.is_none()
            && let (Some(profile), Some(tools)) = (self.video.profile.clone(), self.media_tools())
        {
            let visited = self.video.visited.clone();
            self.video.thumbs = videos::Thumbnailer::thumbnails(profile, visited, tools).ok();
            // It is asked for what was wanted before it was there.
            self.video.wanted_thumbs.clear();
        }
        for _ in 0..4 {
            let makers = [&self.video.thumbs, &self.video.image_thumbs];
            let mut made = makers.into_iter().flatten().filter_map(|t| t.poll());
            let Some((key, thumb)) = made.next() else {
                break;
            };
            changed = true;
            let extent = key.extent();
            let rendered = thumb
                .ok()
                .and_then(|rgba| preview_live::render_image(&rgba, extent));
            let bytes = (extent.width * extent.height * 4) as usize;
            let before = self.video.thumb_images();
            self.video.thumb_cache.insert(key, rendered, bytes);
            release(before, &self.video.thumb_images(), cx);
        }
        // Next wanted work, only when the lists changed.
        let checks = self.wanted_checks();
        let missing: Vec<VideoRef> = checks
            .into_iter()
            .filter(|v| !self.video.checked.contains(v))
            .collect();
        if missing != self.video.wanted_checks
            && let Some(checker) = &self.video.checks
        {
            checker.want(missing.clone());
            self.video.wanted_checks = missing;
        }
        let thumbs: Vec<ThumbKey> = self
            .wanted_pictures()
            .into_iter()
            .filter(|k| !self.video.thumb_cache.contains(k))
            .collect();
        if thumbs != self.video.wanted_thumbs {
            self.video.wanted_thumbs = thumbs.clone();
            let (pictures, posters): (Vec<_>, Vec<_>) = thumbs
                .into_iter()
                .partition(|key| matches!(key, ThumbKey::Image(_)));
            for (maker, keys) in [
                (&self.video.image_thumbs, pictures),
                (&self.video.thumbs, posters),
            ] {
                if let Some(maker) = maker {
                    maker.want(keys);
                }
            }
        }
        changed
    }

    /// Play/Pause for the live video: pauses a playing video, plays one
    /// that is paused, primed or ended (the renderer's report decides).
    pub(crate) fn toggle_video_playback(&mut self) {
        let action = match self.video_plays() {
            true => MediaAction::Pause,
            false => MediaAction::Play,
        };
        self.send_media(action);
    }

    /// The newest request, else what the renderer reports.
    fn video_plays(&self) -> bool {
        let output = self.output.as_ref();
        match output.and_then(Supervisor::media_pending) {
            Some(MediaAction::Play | MediaAction::Restart) => true,
            Some(MediaAction::Pause | MediaAction::Stop) => false,
            Some(MediaAction::Seek(_)) | None => output
                .and_then(Supervisor::media_status)
                .is_none_or(|status| status.state == PlayState::Playing),
        }
    }

    pub(crate) fn restart_video(&mut self) {
        self.send_media(MediaAction::Restart);
    }

    pub(crate) fn stop_video(&mut self) {
        self.send_media(MediaAction::Stop);
    }

    /// The place and the length of the live video, when it can go elsewhere: a
    /// background that repeats has no place that matters (EW8-OBS-099).
    fn seekable(&self) -> Option<(Duration, Duration)> {
        let (_, _, repeat, _) = self.live_video()?;
        let status = self.output.as_ref()?.media_status()?;
        let length = status.duration?;
        if repeat || matches!(status.state, PlayState::Primed | PlayState::Failed) {
            return None;
        }
        let place = match (self.video.held, self.video.sought) {
            (Some(share), _) => length.mul_f32(share),
            (None, Some((place, _))) => place,
            (None, None) => status.position,
        };
        Some((place.min(length), length))
    }

    fn seek_video(&mut self, event: SliderEvent, _: &mut Context<Self>) {
        let held = self.video.held;
        let Some((place, length)) = self.seekable() else {
            return;
        };
        let place = match event {
            SliderEvent::Hold(share) => {
                self.video.held = Some(share);
                return;
            }
            SliderEvent::Release if held.is_none() => return,
            SliderEvent::Release => place,
            SliderEvent::Step(true) => (place + SEEK_STEP).min(length),
            SliderEvent::Step(false) => place.saturating_sub(SEEK_STEP),
            SliderEvent::Edge(true) => length,
            SliderEvent::Edge(false) => Duration::ZERO,
        };
        self.video.held = None;
        // Another slide is on its way: the place was meant for this one.
        let output = self.output.as_ref();
        if output.is_some_and(|o| o.in_flight().or(o.wanted()).is_some()) {
            return;
        }
        self.send_media(MediaAction::Seek(place));
        self.video.sought = Some((place, Instant::now()));
    }

    /// The slider goes back to following the video once it is where it was
    /// sent, or did not get there. True when that shows.
    fn follow_seek(&mut self) -> bool {
        if self.video.held.is_none() && self.video.sought.is_none() {
            return false;
        }
        let there = |(place, since): (Duration, Instant)| {
            since.elapsed() > SEEK_PATIENCE
                || self
                    .output
                    .as_ref()
                    .and_then(Supervisor::media_status)
                    .is_none_or(|s| {
                        s.state == PlayState::Ended || s.position.abs_diff(place) < SEEK_NEAR
                    })
        };
        if self.seekable().is_none() {
            self.video.held = None;
            self.video.sought = None;
        } else if self.video.sought.is_some_and(there) {
            self.video.sought = None;
        } else {
            return false;
        }
        true
    }

    /// Kept for the next session too, so the sound does not come back by
    /// itself when Live is turned off and on.
    pub(crate) fn set_level(&mut self, level: Level) {
        self.level = level;
        if let Some(output) = &mut self.output {
            // Without a connection it goes out with the next one.
            let _ = output.set_level(level, Instant::now());
        }
    }

    pub(crate) fn toggle_mute(&mut self) {
        self.set_level(Level {
            muted: !self.level.muted,
            ..self.level
        });
    }

    fn change_volume(&mut self, event: SliderEvent, _: &mut Context<Self>) {
        if let Some(level) = moved(self.level, event) {
            self.set_level(level);
        }
    }

    /// The speaker and the volume beside Previous and Next, for any slide
    /// (EW8-OBS-099). A narrow pane keeps the speaker.
    pub(crate) fn volume(&self, pane: f32, cx: &mut Context<Self>) -> gpui::Div {
        let level = self.level;
        let (icon, look, label) = match level.muted {
            true => (icons::SPEAKER_OFF, Look::Lit, t!(Msg::OutputUnmute)),
            false => (icons::SPEAKER, Look::Plain, t!(Msg::OutputMute)),
        };
        // The live video has sound and nobody hears it.
        let problem = self
            .live_video()
            .and_then(|_| self.output.as_ref()?.media_status())
            .filter(|s| matches!(s.audio, AudioState::NoDevice | AudioState::Failed))
            .and_then(|s| sound_text(s.audio));
        let button = self
            .icon_button(Control::Mute, "output-mute", label, look, icon, cx)
            .aria_toggled(match level.muted {
                true => Toggled::True,
                false => Toggled::False,
            })
            .tooltip(StatusHint::builder(problem.unwrap_or(label)))
            .when(problem.is_some(), |d| {
                d.relative().child(
                    div()
                        .debug_selector(|| "sound-problem".into())
                        .absolute()
                        .top(px(4.))
                        .right(px(3.))
                        .size(px(7.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(CHROME))
                        .bg(rgb(SENDING)),
                )
            });
        let slider = Slider {
            control: Control::Volume,
            id: "output-volume",
            name: t!(Msg::OutputVolume),
            value: f32::from(level.percent) / 100.,
            text: format!("{}%", level.percent),
            fill: if level.muted { DISABLED } else { ACCENT },
            track: &self.volume_track,
        };
        div()
            .flex()
            .items_center()
            .child(button)
            .when(pane >= VOLUME_PANE_W, |d| {
                d.child(self.slider(slider, Self::change_volume, cx).w(px(84.)))
            })
    }

    pub(crate) fn send_media(&mut self, action: MediaAction) {
        self.video.sought = None;
        if self.live_video().is_none() {
            self.live_message = Some(t!(Msg::NoVideoLive).into());
            return;
        }
        let Some(output) = &mut self.output else {
            return;
        };
        if output.set_media(action, Instant::now()).is_err() {
            self.live_message = Some(t!(Msg::RefusalNotConnected).into());
        }
    }

    /// Live pane transport row, shown while the acknowledged live slide
    /// plays a video: its buttons and where it is (what is presented, not what
    /// was requested). A video that plays once also has Stop, the slider and
    /// the time left.
    pub(crate) fn video_transport(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        self.live_video()?;
        let output = self.output.as_ref();
        let status = output.and_then(Supervisor::media_status);
        let line = transport_line(status);
        let started = status.filter(|s| s.state != PlayState::Primed);
        let failed = started.is_some_and(|s| s.state == PlayState::Failed);
        let rejected = output.and_then(Supervisor::media_rejected).map(|(_, e)| e);
        let seekable = self.seekable();
        let (icon, label) = match self.video_plays() {
            true => (icons::PAUSE, t!(Msg::VideoPause)),
            false => (icons::PLAY, t!(Msg::VideoPlay)),
        };
        let mut button = |control, id, label: &'static str, icon| {
            self.icon_button(control, id, label, Look::Plain, icon, cx)
                .tooltip(StatusHint::builder(label))
        };
        let play = button(Control::VideoPlayPause, "video-play-pause", label, icon).aria_toggled(
            match self.video_plays() {
                true => Toggled::True,
                false => Toggled::False,
            },
        );
        let restart = button(
            Control::VideoRestart,
            "video-restart",
            t!(Msg::VideoRestart),
            icons::RESTART,
        );
        let stop = seekable.map(|_| {
            button(
                Control::VideoStop,
                "video-stop",
                t!(Msg::VideoStop),
                icons::STOP,
            )
        });
        // The first report follows within a frame or two.
        let place = started.map(|status| match seekable {
            _ if failed => t!(Msg::VideoFailed).to_owned(),
            Some((place, _)) => clock_text(place),
            None => position_text(status.position, status.duration),
        });
        let caption = || {
            div()
                .flex_shrink_0()
                .text_size(px(TEXT_CAPTION))
                .text_color(rgb(if failed { ERROR } else { MUTED }))
        };
        Some(
            div()
                .id("video-transport")
                .debug_selector(|| "video-transport".into())
                .role(Role::Group)
                .aria_label(t!(Msg::VideoTransport))
                .accessibility_id("video-transport")
                .h(px(PANE_HEADER_H))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .border_t_1()
                .border_color(rgb(BORDER))
                .child(play)
                .child(restart)
                .children(stop)
                .child(
                    caption()
                        .id("video-position")
                        .debug_selector(|| "video-position".into())
                        .role(Role::Status)
                        .aria_label(line.clone())
                        .accessibility_id("video-position")
                        .px_1()
                        .children(place),
                )
                .children(seekable.map(|(place, length)| {
                    let slider = Slider {
                        control: Control::VideoSeek,
                        id: "video-seek",
                        name: t!(Msg::VideoPlace),
                        value: place.as_secs_f32() / length.as_secs_f32().max(f32::EPSILON),
                        text: position_text(place, Some(length)),
                        fill: ACCENT,
                        track: &self.video.seek_track,
                    };
                    self.slider(slider, Self::seek_video, cx).flex_1()
                }))
                .children(seekable.map(|(place, length)| {
                    caption()
                        .debug_selector(|| "video-time-left".into())
                        .px_1()
                        .child(format!("\u{2212}{}", clock_text(length - place)))
                }))
                .children(rejected.map(|error| {
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(TEXT_CAPTION))
                        .text_color(rgb(ERROR))
                        .child(t!(Msg::VideoCommandRefused, error = error))
                }))
                .into_any_element(),
        )
    }

    /// Media tab sidebar: the Videos and Images categories.
    pub(crate) fn media_sidebar(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut entry = |control: Control, id: &'static str, msg: Msg, category: Category| {
            let active = self.video.category == category
                && self.collections.selected(Shelf::Media).is_none();
            self.button(control, id, t!(msg), cx)
                .aria_selected(active)
                .w_full()
                .justify_start()
                .when(active, |d| {
                    d.bg(rgb(SURFACE))
                        .text_color(rgb(TEXT))
                        .font_weight(FontWeight::MEDIUM)
                })
        };
        div()
            .id("media-sidebar")
            .role(Role::Tree)
            .aria_label(t!(Msg::CollectionsHeader))
            .accessibility_id("collection-tree")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(self.tree_scroll())
            .flex()
            .flex_col()
            .gap(px(1.))
            // The order `tree_child` counts on.
            .child(
                div()
                    .flex_shrink_0()
                    .px_1()
                    .text_size(px(TEXT_SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(MUTED))
                    .child(t!(Msg::MediaHeader)),
            )
            .child(
                div()
                    .id("media-categories")
                    .role(Role::TabList)
                    .aria_label(t!(Msg::MediaHeader))
                    .accessibility_id("media-categories")
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .child(entry(
                        Control::MediaVideos,
                        "media-category-videos",
                        Msg::VideosHeader,
                        Category::Videos,
                    ))
                    .child(entry(
                        Control::MediaImages,
                        "media-category-images",
                        Msg::ImagesEmptyTitle,
                        Category::Images,
                    )),
            )
            .children(self.media_collections(cx))
            .into_any_element()
    }
}
