//! Schedule preflight (M1-11, M2-02): images and videos that are missing or
//! changed since they were chosen, and named fonts that resolve to the
//! bundled fallback. No GPUI types. `check` hashes files and may load fonts,
//! so it runs on `Worker`, never on the UI thread. Policy and limits:
//! `docs/images.md`, `docs/media.md`.
use crate::{
    background::{Background, ImageRef, VideoRef},
    fonts::{self, Fonts},
    format::SlideFormat,
    images::{self, Relinked, Substitute},
    storage::Song,
    videos,
};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
};

/// Distinct image names hashed by one check (each read is at most 8 MiB).
pub const MAX_IMAGE_CHECKS: usize = 256;
/// Distinct font families resolved by one check.
pub const MAX_FONT_CHECKS: usize = 64;
/// Distinct pinned videos fingerprinted by one check (each read is at most
/// 2 MiB, `videos::fingerprint`).
pub const MAX_VIDEO_CHECKS: usize = 64;

/// Where a song uses an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Use {
    /// The song master, behind slides without their own background.
    Master,
    /// The slide's own background; an index into `Song::sections`.
    Slide(usize),
}

/// One pinned image that would render black, with every place it is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageIssue {
    pub image: ImageRef,
    /// `Missing`, `Changed` (hash mismatch), `TooLarge` or `Invalid`.
    pub problem: Substitute,
    pub uses: Vec<Use>,
}

/// One pinned video that would play black, with every place it is used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoIssue {
    pub video: VideoRef,
    /// `Missing`, `Changed` (length or fingerprint differ) or `Invalid`
    /// (unreadable). FFmpeg availability is not a file problem and is not
    /// reported here.
    pub problem: videos::Substitute,
    pub uses: Vec<Use>,
}

/// A named family that is not installed (or no longer loads); those slides
/// render in the bundled DejaVu Sans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontIssue {
    /// As first written in the song, trimmed.
    pub family: String,
    /// Indexes into `Song::sections`.
    pub slides: Vec<usize>,
}

/// Problems of one schedule item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemReport {
    /// Position in the schedule.
    pub index: usize,
    pub title: String,
    pub images: Vec<ImageIssue>,
    pub videos: Vec<VideoIssue>,
    pub fonts: Vec<FontIssue>,
}

/// The profile's logo choice cannot be shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LogoIssue {
    /// `logo.txt` cannot be read or names an unusable file.
    Choice(images::Error),
    /// The chosen image cannot be read. The logo is not pinned to a hash, so
    /// a replaced logo file is not reported.
    Image {
        name: String,
        problem: images::Error,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Only items with at least one issue, in schedule order.
    pub items: Vec<ItemReport>,
    pub logo: Option<LogoIssue>,
    /// False until the shared font catalog has been scanned; fonts are then
    /// not reported rather than all reported missing.
    pub fonts_checked: bool,
    /// Image uses skipped once `MAX_IMAGE_CHECKS` names were hashed.
    pub unchecked_images: usize,
    /// Font uses skipped once `MAX_FONT_CHECKS` families were resolved.
    pub unchecked_fonts: usize,
    /// Video uses skipped once `MAX_VIDEO_CHECKS` pins were fingerprinted.
    pub unchecked_videos: usize,
}

impl Report {
    /// Nothing missing and nothing left unchecked.
    pub fn is_clean(&self) -> bool {
        self.items.is_empty()
            && self.logo.is_none()
            && self.fonts_checked
            && self.unchecked_images == 0
            && self.unchecked_fonts == 0
            && self.unchecked_videos == 0
    }
}

enum Verdict {
    Fine,
    Problem(Substitute),
    /// Past `MAX_IMAGE_CHECKS` distinct names.
    Unchecked,
}

/// Per-name results of one check, so a name is read at most once.
#[derive(Default)]
struct Verdicts {
    hashes: HashMap<String, Result<[u8; 32], Substitute>>,
    /// Why a file whose bytes differ from every pin cannot be decoded.
    damage: HashMap<String, Option<Substitute>>,
}

impl Verdicts {
    fn judge(&mut self, profile: &Path, image: &ImageRef) -> Verdict {
        if !self.hashes.contains_key(&image.name) {
            if self.hashes.len() >= MAX_IMAGE_CHECKS {
                return Verdict::Unchecked;
            }
            let hash = images::content_hash(profile, &image.name);
            self.hashes.insert(image.name.clone(), hash);
        }
        match self.hashes[&image.name] {
            Ok(hash) if hash == image.sha256 => Verdict::Fine,
            Err(problem) => Verdict::Problem(problem),
            // Different bytes: replaced by another image (changed) or by
            // something that no longer decodes (corrupt).
            Ok(_) => {
                let damage = *self
                    .damage
                    .entry(image.name.clone())
                    .or_insert_with(|| images::verify(profile, &image.name).err());
                Verdict::Problem(damage.unwrap_or(Substitute::Changed))
            }
        }
    }
}

/// Per-pin results of one check, so a video is fingerprinted at most once.
#[derive(Default)]
struct VideoVerdicts(HashMap<VideoRef, Result<(), videos::Substitute>>);

impl VideoVerdicts {
    /// `None` past `MAX_VIDEO_CHECKS` distinct pins.
    fn judge(
        &mut self,
        profile: &Path,
        video: &VideoRef,
    ) -> Option<Result<(), videos::Substitute>> {
        if !self.0.contains_key(video) {
            if self.0.len() >= MAX_VIDEO_CHECKS {
                return None;
            }
            let verdict = videos::verify(profile, video).map(|_| ());
            self.0.insert(video.clone(), verdict);
        }
        self.0.get(video).copied()
    }
}

/// Checks only the given pinned videos, as Go Live does for one item.
/// Returns the problems in input order; `None` when `cancelled` turned true.
pub fn check_videos(
    profile: &Path,
    refs: &[VideoRef],
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<(VideoRef, videos::Substitute)>> {
    let mut verdicts = VideoVerdicts::default();
    let mut problems = Vec::new();
    for video in refs {
        if cancelled() {
            return None;
        }
        match verdicts.judge(profile, video) {
            Some(Ok(())) => {}
            Some(Err(problem)) => problems.push((video.clone(), problem)),
            // Reported as unreadable rather than assumed fine.
            None => problems.push((video.clone(), videos::Substitute::Invalid)),
        }
    }
    Some(problems)
}

/// Checks only the given pinned images, as Go Live does for one item.
/// Returns the problems in input order; `None` when `cancelled` turned true.
pub fn check_images(
    profile: &Path,
    refs: &[ImageRef],
    cancelled: &dyn Fn() -> bool,
) -> Option<Vec<(ImageRef, Substitute)>> {
    let mut verdicts = Verdicts::default();
    let mut problems = Vec::new();
    for image in refs {
        if cancelled() {
            return None;
        }
        match verdicts.judge(profile, image) {
            Verdict::Problem(problem) => problems.push((image.clone(), problem)),
            // An unchecked image is reported as unreadable rather than
            // assumed fine.
            Verdict::Unchecked => problems.push((image.clone(), Substitute::Invalid)),
            Verdict::Fine => {}
        }
    }
    Some(problems)
}

/// Checks a schedule's resolved songs (in item order, as `storage::Reply::
/// Schedule` returns them, with each item's theme applied) against the
/// profile and the font store. Images are hashed, not decoded; videos are
/// fingerprinted, not probed. `None` when `cancelled` turned true. Blocking.
pub fn check(
    profile: &Path,
    songs: &[Song],
    fonts: &Fonts,
    cancelled: &dyn Fn() -> bool,
) -> Option<Report> {
    let mut report = Report {
        fonts_checked: fonts.catalog().is_some(),
        ..Report::default()
    };
    let mut verdicts = Verdicts::default();
    let mut video_verdicts = VideoVerdicts::default();
    let mut families: HashMap<String, bool> = HashMap::new();
    for (index, song) in songs.iter().enumerate() {
        if cancelled() {
            return None;
        }
        // What its masters show counts for the slides that show it.
        let song = &*song.laid_out();
        let mut item = ItemReport {
            index,
            title: song.title.clone(),
            images: Vec::new(),
            videos: Vec::new(),
            fonts: Vec::new(),
        };
        let uses = song
            .master
            .as_ref()
            .and_then(|b| b.image_ref())
            .map(|image| (Use::Master, image))
            .into_iter()
            .chain(song.sections.iter().enumerate().flat_map(|(i, s)| {
                let images = s.fills().filter_map(Background::image_ref);
                images.map(move |image| (Use::Slide(i), image))
            }));
        for (at, image) in uses {
            let problem = match verdicts.judge(profile, image) {
                Verdict::Fine => continue,
                Verdict::Unchecked => {
                    report.unchecked_images += 1;
                    continue;
                }
                Verdict::Problem(problem) => problem,
            };
            match item.images.iter_mut().find(|i| i.image == *image) {
                Some(issue) if issue.uses.last() == Some(&at) => {}
                Some(issue) => issue.uses.push(at),
                None => item.images.push(ImageIssue {
                    image: image.clone(),
                    problem,
                    uses: vec![at],
                }),
            }
        }
        let video_uses = song
            .master
            .as_ref()
            .and_then(|b| b.video_ref())
            .map(|video| (Use::Master, video))
            .into_iter()
            .chain(song.sections.iter().enumerate().flat_map(|(i, s)| {
                let videos = s.fills().filter_map(Background::video_ref);
                videos.map(move |video| (Use::Slide(i), video))
            }));
        for (at, video) in video_uses {
            if cancelled() {
                return None;
            }
            let problem = match video_verdicts.judge(profile, video) {
                Some(Ok(())) => continue,
                None => {
                    report.unchecked_videos += 1;
                    continue;
                }
                Some(Err(problem)) => problem,
            };
            match item.videos.iter_mut().find(|i| i.video == *video) {
                Some(issue) if issue.uses.last() == Some(&at) => {}
                Some(issue) => issue.uses.push(at),
                None => item.videos.push(VideoIssue {
                    video: video.clone(),
                    problem,
                    uses: vec![at],
                }),
            }
        }
        if report.fonts_checked {
            let slides = song.sections.iter().enumerate();
            let texts =
                slides.flat_map(|(slide, section)| section.formats().map(move |f| (slide, f)));
            for (slide, format) in texts {
                let Some(family) = format.font.as_deref().map(str::trim) else {
                    continue;
                };
                if family.is_empty() {
                    continue;
                }
                let key = family.to_lowercase();
                if !families.contains_key(&key) {
                    if families.len() >= MAX_FONT_CHECKS {
                        report.unchecked_fonts += 1;
                        continue;
                    }
                    if cancelled() {
                        return None;
                    }
                    let format = SlideFormat {
                        font: Some(family.to_owned()),
                        ..SlideFormat::default()
                    };
                    let missing = fonts.resolve(&format).warning().is_some();
                    families.insert(key.clone(), missing);
                }
                if !families[&key] {
                    continue;
                }
                match item
                    .fonts
                    .iter_mut()
                    .find(|f| f.family.to_lowercase() == key)
                {
                    Some(issue) if issue.slides.last() == Some(&slide) => {}
                    Some(issue) => issue.slides.push(slide),
                    None => item.fonts.push(FontIssue {
                        family: family.to_owned(),
                        slides: vec![slide],
                    }),
                }
            }
        }
        if !item.images.is_empty() || !item.videos.is_empty() || !item.fonts.is_empty() {
            report.items.push(item);
        }
    }
    if cancelled() {
        return None;
    }
    report.logo = match images::read_logo(profile) {
        Ok(None) => None,
        Ok(Some(name)) => images::resource(profile, &name)
            .err()
            .map(|problem| LogoIssue::Image { name, problem }),
        Err(error) => Some(LogoIssue::Choice(error)),
    };
    Some(report)
}

pub enum Request {
    /// Check a schedule's resolved songs, in item order.
    Check(Vec<Song>),
    /// Copy a located file in as `ImageRef` if, and only if, its hash matches.
    Relink(ImageRef, PathBuf),
    /// Check just these pinned images (Go Live on one item).
    Images(Vec<ImageRef>),
    /// Check just these pinned videos (Go Live on one item).
    Videos(Vec<VideoRef>),
    /// Copy a located file in as `video` if, and only if, its length and
    /// fingerprint match. A Go Live check accepted after the first `go_lives`
    /// cancels the copy.
    RelinkVideo {
        video: VideoRef,
        source: PathBuf,
        go_lives: u64,
    },
}

pub enum Reply {
    /// The latest check's generation and report; superseded checks are
    /// cancelled and do not reply.
    Checked(u64, Report),
    Relinked(ImageRef, Result<Relinked, images::Error>),
    /// The generation `check_images` returned and the images that cannot be
    /// shown as pinned (empty: all fine).
    ImagesChecked(u64, Vec<(ImageRef, Substitute)>),
    /// `ImagesChecked` for `check_videos`.
    VideosChecked(u64, Vec<(VideoRef, videos::Substitute)>),
    VideoRelinked(VideoRef, Result<Relinked, videos::Error>),
}

/// One thread, two queued requests and two buffered replies; never blocks
/// the caller. A newer check cancels an older one still running, and a Go
/// Live check cancels a video relink still copying (a multi-gigabyte copy
/// must not hold the service's next Go Live).
pub struct Worker {
    requests: SyncSender<(u64, Request)>,
    replies: Receiver<Reply>,
    /// Generation of the newest accepted check.
    latest: Arc<AtomicU64>,
    /// Go Live checks accepted so far.
    go_live: Arc<AtomicU64>,
    next: u64,
}

impl Worker {
    /// A file a Go Live needs and `profile` lacks is looked up in `others`
    /// (`profile::find_in`); schedule checks and relinks stay in `profile`.
    pub fn start(profile: PathBuf, others: Vec<PathBuf>) -> io::Result<Self> {
        Self::start_gated(profile, others, fonts::shared(), None)
    }

    /// `start` with an explicit font store (tests, other catalogs).
    pub fn start_with(profile: PathBuf, fonts: &'static Fonts) -> io::Result<Self> {
        Self::start_gated(profile, Vec::new(), fonts, None)
    }

    /// `start_with` whose thread waits while `hold` is true before each
    /// request: lets tests keep the queue full without sleeping.
    #[doc(hidden)]
    pub fn start_gated(
        profile: PathBuf,
        others: Vec<PathBuf>,
        fonts: &'static Fonts,
        hold: Option<Arc<AtomicBool>>,
    ) -> io::Result<Self> {
        let (requests, incoming) = mpsc::sync_channel::<(u64, Request)>(2);
        let (outgoing, replies) = mpsc::sync_channel(2);
        let latest = Arc::new(AtomicU64::new(0));
        let newest = latest.clone();
        let go_live = Arc::new(AtomicU64::new(0));
        let go_lives = go_live.clone();
        std::thread::Builder::new()
            .name("sela-preflight".into())
            .spawn(move || {
                while let Ok((generation, request)) = incoming.recv() {
                    while hold.as_ref().is_some_and(|h| h.load(Ordering::Acquire)) {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                    let reply = match request {
                        Request::Check(songs) => {
                            // Greater, not unequal: the caller publishes a
                            // generation after queueing it, so a check may
                            // start before `latest` reaches it.
                            let superseded = || newest.load(Ordering::Acquire) > generation;
                            match check(&profile, &songs, fonts, &superseded) {
                                Some(report) => Reply::Checked(generation, report),
                                None => continue,
                            }
                        }
                        Request::Images(refs) => match check_images(&profile, &refs, &|| false) {
                            Some(mut problems) => {
                                problems.retain(|(image, _)| {
                                    !others.iter().any(|other| {
                                        images::content_hash(other, &image.name) == Ok(image.sha256)
                                    })
                                });
                                Reply::ImagesChecked(generation, problems)
                            }
                            None => continue,
                        },
                        Request::Videos(refs) => match check_videos(&profile, &refs, &|| false) {
                            Some(mut problems) => {
                                problems.retain(|(video, _)| {
                                    !others
                                        .iter()
                                        .any(|other| videos::verify(other, video).is_ok())
                                });
                                Reply::VideosChecked(generation, problems)
                            }
                            None => continue,
                        },
                        Request::RelinkVideo {
                            video,
                            source,
                            go_lives: before,
                        } => {
                            let result = videos::relink(&profile, &video, &source, &mut || {
                                go_lives.load(Ordering::Acquire) != before
                            });
                            Reply::VideoRelinked(video, result)
                        }
                        Request::Relink(image, source) => {
                            let result =
                                images::relink(&profile, &image, &source, &AtomicBool::new(false));
                            Reply::Relinked(image, result)
                        }
                    };
                    if outgoing.send(reply).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            requests,
            replies,
            latest,
            go_live,
            next: 0,
        })
    }

    fn submit(&mut self, request: Request) -> Result<u64, images::Error> {
        let generation = self.next + 1;
        self.requests
            .try_send((generation, request))
            .map_err(|error| match error {
                TrySendError::Full(_) => images::Error::Busy,
                TrySendError::Disconnected(_) => images::Error::Disconnected,
            })?;
        self.next = generation;
        Ok(generation)
    }

    /// Queues a check; its reply carries the returned generation.
    pub fn check(&mut self, songs: Vec<Song>) -> Result<u64, images::Error> {
        let generation = self.submit(Request::Check(songs))?;
        self.latest.store(generation, Ordering::Release);
        Ok(generation)
    }

    /// Queues a check of just these images; the reply carries the returned
    /// generation. Never supersedes a schedule check.
    pub fn check_images(&mut self, refs: Vec<ImageRef>) -> Result<u64, images::Error> {
        let generation = self.submit(Request::Images(refs))?;
        self.go_live.fetch_add(1, Ordering::AcqRel);
        Ok(generation)
    }

    /// `check_images` for videos.
    pub fn check_videos(&mut self, refs: Vec<VideoRef>) -> Result<u64, images::Error> {
        let generation = self.submit(Request::Videos(refs))?;
        self.go_live.fetch_add(1, Ordering::AcqRel);
        Ok(generation)
    }

    /// Queues a video relink; `Busy` or `Disconnected` when it cannot.
    pub fn relink_video(&mut self, video: VideoRef, source: PathBuf) -> Result<(), videos::Error> {
        let go_lives = self.go_live.load(Ordering::Acquire);
        self.submit(Request::RelinkVideo {
            video,
            source,
            go_lives,
        })
        .map(|_| ())
        .map_err(|error| match error {
            images::Error::Busy => videos::Error::Busy,
            _ => videos::Error::Disconnected,
        })
    }

    pub fn relink(&mut self, image: ImageRef, source: PathBuf) -> Result<(), images::Error> {
        self.submit(Request::Relink(image, source)).map(|_| ())
    }

    pub fn poll(&self) -> Option<Result<Reply, images::Error>> {
        match self.replies.try_recv() {
            Ok(reply) => Some(Ok(reply)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(images::Error::Disconnected)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arrangement::SectionId,
        background::Background,
        element::{Elements, SlideKind},
        fonts::Catalog,
        storage::Section,
    };
    use image::ImageEncoder;
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        time::{Duration, Instant},
    };

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut encoded = Vec::new();
        let pixels = vec![90u8; (width * height * 4) as usize];
        image::codecs::png::PngEncoder::new(&mut encoded)
            .write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)
            .unwrap();
        encoded
    }

    fn pin(name: &str, bytes: &[u8]) -> ImageRef {
        ImageRef {
            name: name.into(),
            sha256: Sha256::digest(bytes).into(),
        }
    }

    fn slide(background: Option<&ImageRef>, font: Option<&str>) -> Section {
        Section {
            elements: Default::default(),
            id: SectionId::allocate(),
            label: String::new(),
            lyrics: "Line".into(),
            format: SlideFormat {
                font: font.map(Into::into),
                ..SlideFormat::default()
            },
            background: background.map(|image| Background::image(image.clone())),
        }
    }

    fn song(title: &str, master: Option<Background>, sections: Vec<Section>) -> Song {
        Song {
            masters: Default::default(),
            title: title.into(),
            authors: String::new(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            sections,
            variants: Vec::new(),
            master,
            looping: false,
        }
    }

    /// A catalog holding only the bundled DejaVu Sans file, copied to `dir`.
    fn dejavu(dir: &Path) -> (Fonts, PathBuf) {
        let fonts_dir = dir.join("fonts");
        fs::create_dir_all(&fonts_dir).unwrap();
        let file = fonts_dir.join("DejaVuSans.ttf");
        fs::write(&file, fonts::BUNDLED).unwrap();
        let store = Fonts::new();
        store.install_catalog(Catalog::scan([fonts_dir]));
        (store, file)
    }

    struct Fixture {
        _dir: tempfile::TempDir,
        profile: PathBuf,
        songs: Vec<Song>,
        moved: ImageRef,
        edited: ImageRef,
        /// Where the moved image now lives, outside the profile.
        moved_to: PathBuf,
        fonts: Fonts,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("profile");
        let images = images::images_dir(&profile);
        fs::create_dir_all(&images).unwrap();
        let present = png(4, 2);
        fs::write(images.join("Present.png"), &present).unwrap();
        // Edited in place after it was chosen.
        let chosen = png(3, 3);
        fs::write(images.join("Edited.png"), png(5, 5)).unwrap();
        // Moved out of the profile after it was chosen.
        let moved_bytes = png(6, 2);
        let moved_to = dir.path().join("elsewhere.png");
        fs::write(&moved_to, &moved_bytes).unwrap();
        let present = pin("Present.png", &present);
        let edited = pin("Edited.png", &chosen);
        let moved = pin("Moved.png", &moved_bytes);
        let songs = vec![
            song(
                "Amazing",
                Some(Background::image(present.clone())),
                vec![slide(None, None), slide(None, Some("DejaVu Sans"))],
            ),
            song(
                "Grace",
                Some(Background::image(moved.clone())),
                vec![
                    slide(Some(&edited), None),
                    slide(Some(&moved), Some("dejavu sans")),
                    slide(None, Some("Imaginary Sans")),
                    slide(None, Some(" imaginary SANS ")),
                ],
            ),
            song("Plain", Some(Background::color([10, 20, 30])), vec![]),
            song(
                "Second Grace",
                None,
                vec![slide(Some(&edited), None), slide(Some(&present), None)],
            ),
        ];
        let (fonts, _) = dejavu(dir.path());
        Fixture {
            profile,
            songs,
            moved,
            edited,
            moved_to,
            fonts,
            _dir: dir,
        }
    }

    fn expected(f: &Fixture) -> Report {
        Report {
            items: vec![
                ItemReport {
                    index: 1,
                    title: "Grace".into(),
                    images: vec![
                        ImageIssue {
                            image: f.moved.clone(),
                            problem: Substitute::Missing,
                            uses: vec![Use::Master, Use::Slide(1)],
                        },
                        ImageIssue {
                            image: f.edited.clone(),
                            problem: Substitute::Changed,
                            uses: vec![Use::Slide(0)],
                        },
                    ],
                    videos: vec![],
                    fonts: vec![FontIssue {
                        family: "Imaginary Sans".into(),
                        slides: vec![2, 3],
                    }],
                },
                ItemReport {
                    index: 3,
                    title: "Second Grace".into(),
                    images: vec![ImageIssue {
                        image: f.edited.clone(),
                        problem: Substitute::Changed,
                        uses: vec![Use::Slide(0)],
                    }],
                    videos: vec![],
                    fonts: vec![],
                },
            ],
            logo: None,
            fonts_checked: true,
            unchecked_images: 0,
            unchecked_fonts: 0,
            unchecked_videos: 0,
        }
    }

    #[test]
    fn preflight_reports_missing_and_changed_images_and_missing_fonts() {
        let f = fixture();
        let report = check(&f.profile, &f.songs, &f.fonts, &|| false).unwrap();
        assert_eq!(report, expected(&f));
        assert!(!report.is_clean());
        let clean = check(&f.profile, &f.songs[..1], &f.fonts, &|| false).unwrap();
        assert!(clean.is_clean(), "{clean:?}");
        assert_eq!(check(&f.profile, &f.songs, &f.fonts, &|| true), None);
    }

    #[test]
    fn preflight_reports_the_font_of_an_element_once_per_slide() {
        use crate::element::{Element, tests::FRAME};
        let f = fixture();
        let boxed = |words: &str, font: &str| Element {
            words: words.into(),
            format: SlideFormat {
                font: Some(font.into()),
                ..SlideFormat::default()
            },
            ..Element::text(FRAME)
        };
        let mut plain = slide(None, Some("Lost Font"));
        plain.elements.list = vec![
            boxed("One", "Lost Font"),
            boxed("Two", "Gone Font"),
            boxed(" ", "Unused Font"),
        ];
        let songs = [song("Boxes", None, vec![slide(None, None), plain])];
        let report = check(&f.profile, &songs, &f.fonts, &|| false).unwrap();
        let fonts = report.items[0].fonts.iter();
        let fonts: Vec<_> = fonts.map(|f| (&f.family[..], &f.slides[..])).collect();
        assert_eq!(fonts, [("Lost Font", &[1][..]), ("Gone Font", &[1][..])]);
    }

    #[test]
    fn preflight_reports_the_pictures_on_a_slide_once_each() {
        let f = fixture();
        let picture = |image: &ImageRef| {
            crate::element::Element::picture(image.clone(), crate::element::tests::FRAME)
        };
        let mut full = slide(Some(&f.moved), None);
        full.elements.list = vec![picture(&f.moved), picture(&f.edited), picture(&f.edited)];
        let songs = [song("Pictures", None, vec![slide(None, None), full])];
        let report = check(&f.profile, &songs, &f.fonts, &|| false).unwrap();
        let images = report.items[0].images.iter();
        let images: Vec<_> = images.map(|i| (&i.image, &i.uses[..])).collect();
        let second = [Use::Slide(1)];
        assert_eq!(images, [(&f.moved, &second[..]), (&f.edited, &second[..])]);
    }

    #[test]
    fn preflight_reports_the_video_on_a_slide_once() {
        let f = fixture();
        let film = crate::element::tests::film("Lost.mp4");
        let lost = film.video().unwrap().clone();
        let mut full = slide(None, None);
        full.elements.list = vec![film];
        let mut both = full.clone();
        both.background = Some(Background::video(lost.clone()));
        let songs = [song("Videos", None, vec![full, both])];
        let report = check(&f.profile, &songs, &f.fonts, &|| false).unwrap();
        let videos = report.items[0].videos.iter();
        let videos: Vec<_> = videos.map(|v| (&v.video, &v.uses[..])).collect();
        assert_eq!(videos, [(&lost, &[Use::Slide(0), Use::Slide(1)][..])]);
    }

    #[test]
    fn preflight_reports_the_logo_and_unscanned_fonts() {
        let f = fixture();
        fs::write(f.profile.join(images::LOGO_FILE), "Logo.png\n").unwrap();
        let report = check(&f.profile, &f.songs[..1], &f.fonts, &|| false).unwrap();
        assert_eq!(
            report.logo,
            Some(LogoIssue::Image {
                name: "Logo.png".into(),
                problem: images::Error::Missing,
            })
        );
        fs::write(f.profile.join(images::LOGO_FILE), "..\\Logo.png\n").unwrap();
        let report = check(&f.profile, &f.songs[..1], &f.fonts, &|| false).unwrap();
        assert_eq!(
            report.logo,
            Some(LogoIssue::Choice(images::Error::InvalidName))
        );
        fs::write(f.profile.join(images::LOGO_FILE), "Present.png\n").unwrap();
        let report = check(&f.profile, &f.songs[..1], &f.fonts, &|| false).unwrap();
        assert_eq!(report.logo, None);
        // Without a scanned catalog fonts are unchecked, not all missing.
        let unscanned = Fonts::new();
        let report = check(&f.profile, &f.songs, &unscanned, &|| false).unwrap();
        assert!(!report.fonts_checked && !report.is_clean());
        assert!(report.items.iter().all(|item| item.fonts.is_empty()));
    }

    #[test]
    fn preflight_reports_a_catalogued_font_whose_file_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let (fonts, file) = dejavu(dir.path());
        fs::remove_file(file).unwrap();
        let songs = [song("Hymn", None, vec![slide(None, Some("DejaVu Sans"))])];
        let report = check(dir.path(), &songs, &fonts, &|| false).unwrap();
        assert_eq!(
            report.items[0].fonts,
            [FontIssue {
                family: "DejaVu Sans".into(),
                slides: vec![0],
            }]
        );
    }

    #[test]
    fn preflight_work_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let (fonts, _) = dejavu(dir.path());
        let names: Vec<ImageRef> = (0..=MAX_IMAGE_CHECKS)
            .map(|n| pin(&format!("gone {n}.png"), &[n as u8]))
            .collect();
        let families: Vec<String> = (0..=MAX_FONT_CHECKS)
            .map(|n| format!("Absent {n}"))
            .collect();
        let sections = names
            .iter()
            .zip(families.iter().map(Some).chain(std::iter::repeat(None)))
            .map(|(image, family)| slide(Some(image), family.map(String::as_str)))
            .collect();
        let report = check(dir.path(), &[song("Long", None, sections)], &fonts, &|| {
            false
        })
        .unwrap();
        assert_eq!(report.items[0].images.len(), MAX_IMAGE_CHECKS);
        assert_eq!(report.items[0].fonts.len(), MAX_FONT_CHECKS);
        assert_eq!((report.unchecked_images, report.unchecked_fonts), (1, 1));
        assert!(!report.is_clean());
    }

    #[test]
    fn worker_checks_then_relinks_only_a_matching_file() {
        let f = fixture();
        let fonts: &'static Fonts = Box::leak(Box::new(Fonts::new()));
        fonts.install(f.fonts.catalog().unwrap());
        let mut worker = Worker::start_with(f.profile.clone(), fonts).unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        let wait = |worker: &Worker| loop {
            if let Some(reply) = worker.poll() {
                return reply.unwrap();
            }
            assert!(Instant::now() < end, "bounded wait");
            std::thread::sleep(Duration::from_millis(2));
        };
        let first = worker.check(f.songs.clone()).unwrap();
        assert!(matches!(wait(&worker),
            Reply::Checked(generation, report) if generation == first && report == expected(&f)));
        // The changed image's current file is another image: refused.
        worker.relink(f.edited.clone(), f.moved_to.clone()).unwrap();
        assert!(matches!(wait(&worker),
            Reply::Relinked(image, Err(images::Error::Mismatch)) if image == f.edited));
        worker.relink(f.moved.clone(), f.moved_to.clone()).unwrap();
        assert!(matches!(wait(&worker),
            Reply::Relinked(image, Ok(Relinked::Restored)) if image == f.moved));
        let second = worker.check(f.songs.clone()).unwrap();
        assert!(second > first);
        let Reply::Checked(generation, report) = wait(&worker) else {
            panic!("expected a check");
        };
        assert_eq!(generation, second);
        let grace = &report.items[0];
        assert_eq!(grace.index, 1);
        assert!(grace.images.iter().all(|issue| issue.image != f.moved));
        assert_eq!(grace.images.len(), 1);
    }

    #[test]
    fn corrupt_replacements_are_reported_apart_from_missing_and_changed() {
        let f = fixture();
        let images = images::images_dir(&f.profile);
        // Random bytes and a truncated PNG replace pinned images: corrupt,
        // neither "missing" nor "changed".
        let truncated = png(8, 8);
        fs::write(images.join("Present.png"), b"not an image at all").unwrap();
        fs::write(images.join("Edited.png"), &truncated[..truncated.len() / 2]).unwrap();
        let report = check(&f.profile, &f.songs, &f.fonts, &|| false).unwrap();
        let problems: Vec<(&str, Substitute)> = report
            .items
            .iter()
            .flat_map(|item| &item.images)
            .map(|issue| (issue.image.name.as_str(), issue.problem))
            .collect();
        assert_eq!(
            problems,
            [
                ("Present.png", Substitute::Invalid),
                ("Moved.png", Substitute::Missing),
                ("Edited.png", Substitute::Invalid),
                ("Edited.png", Substitute::Invalid),
                ("Present.png", Substitute::Invalid),
            ]
        );
        assert_eq!(report.items[0].index, 0);
        fs::write(images.join("Present.png"), b"").unwrap();
        let present = pin("Present.png", &png(4, 2));
        let found = check_images(&f.profile, std::slice::from_ref(&present), &|| false).unwrap();
        assert_eq!(found, [(present, Substitute::Invalid)]);
    }

    #[test]
    fn check_images_reports_only_the_given_pins() {
        let f = fixture();
        let present = pin("Present.png", &png(4, 2));
        let all = [present.clone(), f.moved.clone(), f.edited.clone()];
        assert_eq!(
            check_images(&f.profile, &all, &|| false).unwrap(),
            [
                (f.moved.clone(), Substitute::Missing),
                (f.edited.clone(), Substitute::Changed)
            ]
        );
        assert!(
            check_images(&f.profile, &[present], &|| false)
                .unwrap()
                .is_empty()
        );
        assert_eq!(check_images(&f.profile, &all, &|| true), None);
    }

    /// A profile with `Kept.mp4` intact, `Edited.mp4` rewritten after it
    /// was pinned, and `Gone.mp4` pinned but never copied in. Video bytes
    /// need not decode: preflight fingerprints, it does not probe.
    struct Clips {
        _dir: tempfile::TempDir,
        profile: PathBuf,
        kept: VideoRef,
        edited: VideoRef,
        gone: VideoRef,
        /// The gone clip's original bytes, outside the profile.
        gone_at: PathBuf,
    }

    fn clips() -> Clips {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("profile");
        let folder = videos::videos_dir(&profile);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("Kept.mp4"), b"kept clip").unwrap();
        fs::write(folder.join("Edited.mp4"), b"first cut").unwrap();
        let kept = videos::video_ref(&profile, "Kept.mp4").unwrap();
        let edited = videos::video_ref(&profile, "Edited.mp4").unwrap();
        fs::write(folder.join("Edited.mp4"), b"second cut").unwrap();
        let gone_at = dir.path().join("Gone.mp4");
        fs::write(&gone_at, b"gone clip").unwrap();
        let (bytes, fingerprint) = videos::fingerprint(&gone_at).unwrap();
        let gone = VideoRef {
            name: "Gone.mp4".into(),
            bytes,
            fingerprint,
        };
        Clips {
            _dir: dir,
            profile,
            kept,
            edited,
            gone,
            gone_at,
        }
    }

    fn video_slide(video: &VideoRef) -> Section {
        Section {
            background: Some(Background::video(video.clone())),
            ..slide(None, None)
        }
    }

    #[test]
    fn what_a_master_shows_is_missing_on_the_slides_of_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let [logo, sky] = ["Logo.png", "Sky.png"].map(|name| pin(name, name.as_bytes()));
        let slides = [SlideKind::Title, SlideKind::Blank].map(|kind| Section {
            elements: Elements::of_kind(kind),
            lyrics: String::new(),
            ..slide(None, None)
        });
        let mut notices = song("Notices", None, slides.into());
        notices.set_masters(crate::element::tests::masters(logo, sky));
        let report = check(dir.path(), &[notices], &Fonts::new(), &|| false).unwrap();
        let images = report.items[0].images.iter();
        let mut images: Vec<_> = images
            .map(|issue| (issue.image.name.as_str(), issue.uses.clone()))
            .collect();
        images.sort_by_key(|(name, _)| *name);
        let both = vec![Use::Slide(0), Use::Slide(1)];
        assert_eq!(
            images,
            [("Logo.png", both), ("Sky.png", vec![Use::Slide(1)])]
        );
    }

    #[test]
    fn preflight_reports_missing_and_changed_videos_on_masters_and_slides() {
        let c = clips();
        let songs = [
            song(
                "Motion",
                Some(Background::video(c.gone.clone())),
                vec![
                    slide(None, None),
                    video_slide(&c.edited),
                    video_slide(&c.gone),
                ],
            ),
            song("Kept", Some(Background::video(c.kept.clone())), vec![]),
        ];
        let report = check(&c.profile, &songs, &Fonts::new(), &|| false).unwrap();
        assert_eq!(report.items.len(), 1, "{report:?}");
        assert_eq!(report.items[0].index, 0);
        assert_eq!(
            report.items[0].videos,
            [
                VideoIssue {
                    video: c.gone.clone(),
                    problem: videos::Substitute::Missing,
                    uses: vec![Use::Master, Use::Slide(2)],
                },
                VideoIssue {
                    video: c.edited.clone(),
                    problem: videos::Substitute::Changed,
                    uses: vec![Use::Slide(1)],
                },
            ]
        );
        assert!(report.items[0].images.is_empty());
        let fine = check(&c.profile, &songs[1..], &Fonts::new(), &|| false).unwrap();
        assert!(fine.items.is_empty() && fine.unchecked_videos == 0);
    }

    #[test]
    fn video_checks_are_bounded_and_go_live_checks_only_the_given_pins() {
        let c = clips();
        let pins: Vec<VideoRef> = (0..=MAX_VIDEO_CHECKS)
            .map(|n| VideoRef {
                name: format!("gone {n}.mp4"),
                bytes: n as u64,
                fingerprint: [n as u8; 32],
            })
            .collect();
        let sections = pins.iter().map(video_slide).collect();
        let report = check(
            &c.profile,
            &[song("Long", None, sections)],
            &Fonts::new(),
            &|| false,
        )
        .unwrap();
        assert_eq!(report.items[0].videos.len(), MAX_VIDEO_CHECKS);
        assert_eq!(report.unchecked_videos, 1);
        assert!(!report.is_clean());
        let all = [c.kept.clone(), c.gone.clone(), c.edited.clone()];
        assert_eq!(
            check_videos(&c.profile, &all, &|| false).unwrap(),
            [
                (c.gone.clone(), videos::Substitute::Missing),
                (c.edited.clone(), videos::Substitute::Changed),
            ]
        );
        assert_eq!(check_videos(&c.profile, &all, &|| true), None);
        // Past the bound a pin is reported unreadable, never assumed fine.
        let mut many = pins.clone();
        many.push(c.kept.clone());
        let found = check_videos(&c.profile, &many, &|| false).unwrap();
        assert_eq!(
            found.last(),
            Some(&(c.kept.clone(), videos::Substitute::Invalid))
        );
    }

    fn wait_reply(worker: &Worker) -> Reply {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(reply) = worker.poll() {
                return reply.unwrap();
            }
            assert!(Instant::now() < end, "bounded wait");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn worker_relinks_only_a_video_whose_fingerprint_matches() {
        let c = clips();
        let mut worker = Worker::start(c.profile.clone(), Vec::new()).unwrap();
        let generation = worker.check_videos(vec![c.gone.clone()]).unwrap();
        assert!(matches!(wait_reply(&worker),
            Reply::VideosChecked(g, problems)
                if g == generation && problems == [(c.gone.clone(), videos::Substitute::Missing)]));
        // Another clip is refused and nothing is written.
        let other = c.profile.join("other.mp4");
        fs::write(&other, b"other clip").unwrap();
        worker.relink_video(c.gone.clone(), other).unwrap();
        assert!(matches!(wait_reply(&worker),
            Reply::VideoRelinked(video, Err(videos::Error::Mismatch)) if video == c.gone));
        assert!(!videos::videos_dir(&c.profile).join("Gone.mp4").exists());
        // The changed clip's name holds other bytes: never replaced.
        let (bytes, fingerprint) = videos::fingerprint(&c.gone_at).unwrap();
        let taken = VideoRef {
            name: "Edited.mp4".into(),
            bytes,
            fingerprint,
        };
        worker
            .relink_video(taken.clone(), c.gone_at.clone())
            .unwrap();
        assert!(matches!(
            wait_reply(&worker),
            Reply::VideoRelinked(_, Err(videos::Error::NameTaken))
        ));
        assert_eq!(
            fs::read(videos::videos_dir(&c.profile).join("Edited.mp4")).unwrap(),
            b"second cut"
        );
        worker
            .relink_video(c.gone.clone(), c.gone_at.clone())
            .unwrap();
        assert!(matches!(wait_reply(&worker),
            Reply::VideoRelinked(video, Ok(Relinked::Restored)) if video == c.gone));
        assert_eq!(
            videos::verify(&c.profile, &c.gone).ok(),
            Some(videos::path(&c.profile, "Gone.mp4"))
        );
        worker
            .relink_video(c.gone.clone(), c.gone_at.clone())
            .unwrap();
        assert!(matches!(
            wait_reply(&worker),
            Reply::VideoRelinked(_, Ok(Relinked::AlreadyPresent))
        ));
        // No temporary is left behind by any of them.
        let left: Vec<String> = fs::read_dir(videos::videos_dir(&c.profile))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.starts_with('.'))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_go_live_check_cancels_a_video_relink_still_queued_or_copying() {
        let c = clips();
        let hold = Arc::new(AtomicBool::new(true));
        let fonts: &'static Fonts = Box::leak(Box::new(Fonts::new()));
        let mut worker =
            Worker::start_gated(c.profile.clone(), Vec::new(), fonts, Some(hold.clone())).unwrap();
        worker
            .relink_video(c.gone.clone(), c.gone_at.clone())
            .unwrap();
        let generation = worker.check_videos(vec![c.gone.clone()]).unwrap();
        hold.store(false, Ordering::Release);
        assert!(matches!(wait_reply(&worker),
            Reply::VideoRelinked(video, Err(videos::Error::Cancelled)) if video == c.gone));
        assert!(matches!(wait_reply(&worker),
            Reply::VideosChecked(g, problems) if g == generation && problems.len() == 1));
        assert!(!videos::videos_dir(&c.profile).join("Gone.mp4").exists());
    }

    #[test]
    fn worker_checks_just_the_images_without_superseding_a_schedule_check() {
        let f = fixture();
        let mut worker = Worker::start(f.profile.clone(), Vec::new()).unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        let first = worker.check(f.songs.clone()).unwrap();
        let second = worker.check_images(vec![f.moved.clone()]).unwrap();
        assert!(second > first);
        let mut seen = Vec::new();
        while seen.len() < 2 {
            match worker.poll() {
                Some(reply) => seen.push(reply.unwrap()),
                None => {
                    assert!(Instant::now() < end, "bounded wait");
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
        assert!(
            seen.iter()
                .any(|r| matches!(r, Reply::Checked(g, _) if *g == first))
        );
        assert!(seen.iter().any(|r| matches!(r,
            Reply::ImagesChecked(g, problems)
                if *g == second && problems == &[(f.moved.clone(), Substitute::Missing)])));
    }
}
