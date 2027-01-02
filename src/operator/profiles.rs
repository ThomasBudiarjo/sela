//! Switching between local profiles (M1-12b, EW8-OBS-077).
//!
//! The target is locked and its library opened in the background first, so a
//! target that cannot be opened changes nothing here. Then this profile is
//! flushed (settings, autosave marked clean), and the operator is built again
//! for the new folder. Everything that belongs to a profile therefore starts
//! empty by construction; only what [`Operator::adopt`] names is carried over:
//! the outputs with all of Live, the masks, and the previewed item. As in
//! EasyWorship the audience sees nothing of the switch.
use super::*;
use sela::{
    bundle,
    profile::{
        LockError, ProfileLock,
        registry::{self, Profile, Registry},
    },
    settings::{self, Settings},
};

mod manager;
use manager::Manager;

/// Where the list of profiles is kept; `main` sets it. Without it the
/// Profiles menu shows one inert row.
pub(crate) struct ProfileRegistry(pub(crate) Registry);

impl gpui::Global for ProfileRegistry {}

/// The profile folders this process holds. The first stays held until Sela
/// ends, also after a switch: its `Logs` folder names the running renderers,
/// and a second Sela on that profile would end them as left behind.
#[derive(Default)]
pub(crate) struct HeldProfiles(Vec<(PathBuf, ProfileLock)>);

impl gpui::Global for HeldProfiles {}

impl HeldProfiles {
    pub(crate) fn hold(&mut self, folder: PathBuf, lock: ProfileLock) {
        self.0.push((folder, lock));
    }

    /// The first is the profile this run started with.
    fn folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.0.iter().map(|(folder, _)| folder)
    }

    pub(crate) fn holds(&self, folder: &Path) -> bool {
        self.folders().any(|held| held == folder)
    }

    /// `current` is open now; any other but the first is let go.
    fn keep(&mut self, current: &Path) {
        let mut index = 0;
        self.0.retain(|(held, _)| {
            index += 1;
            index == 1 || held == current
        });
    }
}

/// How long this profile may take to finish its writes. After that the
/// switch is given up and nothing has changed.
const LEAVE_WAIT: Duration = Duration::from_secs(5);
const LEAVE_POLL: Duration = Duration::from_millis(25);
const OPEN_POLL: Duration = Duration::from_millis(5);

#[derive(Default)]
pub(crate) struct ProfilesState {
    /// As on disk, plus the folders open here that are not on the list.
    pub(crate) list: Vec<Profile>,
    /// How many of them are on the list on disk; they come first.
    listed: usize,
    _load: Option<Task<()>>,
    /// Profiles Manager…, while it is open.
    pub(crate) manager: Option<Manager>,
    /// A change to the list on its way to the disk.
    writing: Option<Task<()>>,
    rows: Vec<FocusHandle>,
    scroll: gpui::ScrollHandle,
    pub(crate) switching: Option<Switch>,
    /// Folders opened earlier in this run: Live may still need their images.
    visited: Vec<PathBuf>,
    /// The next logo reply is the new profile's own.
    logo_expected: bool,
    /// That logo, while the Logo mask still shows the old one.
    next_logo: Option<Option<images::Logo>>,
}

impl ProfilesState {
    pub(crate) fn new(visited: Vec<PathBuf>) -> Self {
        Self {
            visited,
            ..Self::default()
        }
    }
}

pub(crate) struct Switch {
    folder: PathBuf,
    /// The schedule the operator agreed to leave; a later edit asks again.
    schedule: (u64, Vec<Pin>),
    task: Task<()>,
}

/// A profile locked and opened, ready to take over.
struct Opened {
    folder: PathBuf,
    /// `None` when this process holds the folder already.
    lock: Option<ProfileLock>,
    worker: Worker,
    settings: Settings,
}

enum OpenError {
    Missing,
    InUse,
    Lock(std::io::ErrorKind),
    Library(storage::Error),
}

/// Blocking: background threads only.
fn open(folder: PathBuf, held: bool) -> Result<Opened, OpenError> {
    // Never made here: an unplugged drive must not turn into an empty profile.
    if !folder.is_dir() {
        return Err(OpenError::Missing);
    }
    let lock = if held {
        None
    } else {
        Some(ProfileLock::acquire(&folder).map_err(|error| match error {
            LockError::Held => OpenError::InUse,
            LockError::Unavailable(error) => OpenError::Lock(error.kind()),
        })?)
    };
    let mut worker = Worker::open(bundle::library_in(&folder)).map_err(OpenError::Library)?;
    loop {
        match worker.poll() {
            Some(Ok(_)) => break,
            Some(Err(error)) => return Err(OpenError::Library(error)),
            None => std::thread::sleep(OPEN_POLL),
        }
    }
    let settings = settings::peek(&settings::path_in(&folder)).unwrap_or_default();
    Ok(Opened {
        folder,
        lock,
        worker,
        settings,
    })
}

/// The name shown for a profile; the first one's follows the UI language.
fn shown_name(profile: &Profile) -> String {
    if profile.name == registry::DEFAULT_NAME {
        t!(Msg::BarDefault).into()
    } else {
        profile.name.clone()
    }
}

impl Operator {
    /// Reads the list of profiles off the UI thread.
    pub(crate) fn load_profiles(&mut self, cx: &mut Context<Self>) {
        let Some(registry) = cx.try_global::<ProfileRegistry>().map(|r| r.0.clone()) else {
            return;
        };
        let read = cx
            .background_executor()
            .spawn(async move { registry.load() });
        self.profiles._load = Some(cx.spawn(async move |this, cx| {
            let loaded = read.await;
            let _ = this.update(cx, |this, cx| this.profiles_loaded(loaded, cx));
        }));
    }

    fn profiles_loaded(
        &mut self,
        loaded: Result<registry::Profiles, registry::Error>,
        cx: &mut Context<Self>,
    ) {
        match loaded {
            Ok(profiles) => {
                self.profiles.listed = profiles.list.len();
                self.profiles.list = profiles.list;
            }
            // The rows read before stay.
            Err(error) => {
                sela::diagnostics::note(format!("profile list unavailable: {error:?}"));
                self.schedule_message = Some(t!(Msg::ProfileListUnreadable).into());
            }
        }
        // Opened by path: the profile stays in reach until Sela ends.
        let held = cx.try_global::<HeldProfiles>();
        let open = held.into_iter().flat_map(HeldProfiles::folders);
        for folder in open.chain(&self.profile) {
            if !self.profiles.list.iter().any(|p| p.folder == *folder) {
                let name = folder.file_name().unwrap_or(folder.as_os_str());
                self.profiles.list.push(Profile {
                    name: name.to_string_lossy().into_owned(),
                    folder: folder.clone(),
                });
            }
        }
        cx.notify();
    }

    /// Rows of the Profiles menu; one inert row without a list.
    pub(crate) fn profile_rows(&self) -> usize {
        self.profiles.list.len().clamp(1, u8::MAX.into())
    }

    pub(crate) fn profile_at(&self, index: usize) -> Option<&Profile> {
        self.profiles.list.get(index)
    }

    pub(crate) fn profile_label(&self, index: usize) -> String {
        self.profile_at(index)
            .map_or_else(|| t!(Msg::BarDefault).into(), shown_name)
    }

    pub(crate) fn is_current_profile(&self, index: usize) -> bool {
        self.profile_at(index)
            .is_none_or(|p| Some(&p.folder) == self.profile.as_ref())
    }

    /// The profile being opened, once that takes long enough to be named.
    pub(crate) fn profile_opening(&self) -> Option<String> {
        let switch = self.profiles.switching.as_ref()?;
        self.waits
            .profile
            .slow()
            .then(|| self.name_of(&switch.folder))
    }

    fn name_of(&self, folder: &Path) -> String {
        self.profiles
            .list
            .iter()
            .find(|p| p.folder == folder)
            .map(shown_name)
            .unwrap_or_default()
    }

    /// A Profiles menu row. Unsaved schedule changes are asked about first.
    pub(crate) fn choose_profile(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.profiles.list.get(index).map(|p| p.folder.clone()) else {
            return;
        };
        if self.profile.as_ref() == Some(&folder) || self.profiles.switching.is_some() {
            return;
        }
        if self.profile_busy() {
            self.schedule_message = Some(t!(Msg::ProfileBusy).into());
        } else {
            self.guard(Then::Switch(folder), window, cx);
        }
    }

    /// Work that belongs to this profile and must end in it.
    fn profile_busy(&self) -> bool {
        self.schedule_busy()
            || self.song_import.active()
            || self.presentation_running()
            || self.bundles.running()
            || self.assistant.running()
            || self.media_files.busy()
            || self.autosave.offer.is_some()
            || self.close_in_progress()
    }

    pub(crate) fn begin_switch(
        &mut self,
        folder: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let held = cx
            .try_global::<HeldProfiles>()
            .is_some_and(|held| held.holds(&folder));
        let target = folder.clone();
        let opening = cx
            .background_executor()
            .spawn(async move { open(target, held) });
        let task = cx.spawn_in(window, async move |this, cx| {
            let opened = match opening.await {
                Ok(opened) => opened,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        this.switch_failed(error);
                        cx.notify();
                    });
                    return;
                }
            };
            let _ = this.update_in(cx, |this, window, _| this.save_layout(window));
            let started = cx.background_executor().now();
            loop {
                let left = this.update_in(cx, |this, _, cx| this.left_profile(cx));
                match left {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(_) => return,
                }
                if cx.background_executor().now() - started >= LEAVE_WAIT {
                    let _ = this.update(cx, |this, cx| {
                        this.end_switch();
                        this.schedule_message = Some(t!(Msg::ProfileBusy).into());
                        cx.notify();
                    });
                    return;
                }
                cx.background_executor().timer(LEAVE_POLL).await;
            }
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(switch) = this.end_switch() else {
                    return;
                };
                if this.schedule.is_dirty() && this.schedule_state() != switch.schedule {
                    this.guard(Then::Switch(switch.folder), window, cx);
                } else if !this.item_words_wait(cx) {
                    this.adopt(opened, window, cx);
                }
                cx.notify();
            });
        });
        self.profiles.switching = Some(Switch {
            folder,
            schedule: self.schedule_state(),
            task,
        });
    }

    fn schedule_state(&self) -> (u64, Vec<Pin>) {
        (self.schedule.document(), self.schedule.pins().collect())
    }

    /// The task that calls this is the one kept in the state, so it is
    /// detached instead of dropped.
    fn end_switch(&mut self) -> Option<Switch> {
        let mut switch = self.profiles.switching.take()?;
        std::mem::replace(&mut switch.task, Task::ready(())).detach();
        Some(switch)
    }

    fn switch_failed(&mut self, error: OpenError) {
        let Some(switch) = self.end_switch() else {
            return;
        };
        let name = self.name_of(&switch.folder);
        self.schedule_message = Some(match error {
            OpenError::Missing => t!(Msg::ProfileMissing, name = name),
            OpenError::InUse => t!(Msg::ProfileInUse, name = name),
            OpenError::Lock(kind) => {
                t!(
                    Msg::ProfileOpenFailed,
                    name = name,
                    error = bundles::io_line(kind)
                )
            }
            OpenError::Library(error) => t!(
                Msg::ProfileOpenFailed,
                name = name,
                error = bundles::library_line(error)
            ),
        });
    }

    /// Everything this profile still has to write is on disk, and its run is
    /// marked clean. Until then, asks for what is missing.
    fn left_profile(&mut self, cx: &mut Context<Self>) -> bool {
        self.poll(cx);
        // Only what would be lost: a damaged library whose reads keep failing
        // must not keep the operator in its profile.
        let reading = matches!(
            self.request,
            None | Some(
                Request::Open
                    | Request::Catalog
                    | Request::Search
                    | Request::Presentations
                    | Request::Song(_)
                    | Request::ItemSlides(..)
                    | Request::UpdateScan { .. }
                    | Request::RecoveryCheck(_)
                    | Request::Themes(resources::ThemeJob::Load)
            )
        );
        let going_live = self.waits_to_go_live() || self.assets.is_held();
        if self.dialog.is_some()
            || self.playlists_waiting()
            || self.profile_busy()
            || !reading
            || going_live
            || self.queued.is_some()
            || !self.settings_idle()
        {
            return false;
        }
        self.autosave_flushed()
    }

    /// Becomes the operator of `opened`. Live, its outputs and the previewed
    /// item are carried; the rest of the old profile is dropped.
    fn adopt(&mut self, opened: Opened, window: &mut Window, cx: &mut Context<Self>) {
        let Opened {
            folder,
            lock,
            worker,
            settings,
        } = opened;
        crate::song_library::close_item_editors(None, cx);
        let held = cx.default_global::<HeldProfiles>();
        if let Some(lock) = lock {
            held.hold(folder.clone(), lock);
        }
        // The first profile may have had no lock, which turned autosave off.
        if cx.has_global::<AutosaveRefused>() {
            cx.remove_global::<AutosaveRefused>();
            cx.set_global(AutosaveSetup(sela::autosave::Config::system()));
        }
        let mut visited = std::mem::take(&mut self.profiles.visited);
        visited.retain(|visited| Some(visited) != self.profile.as_ref());
        visited.extend(self.profile.clone());
        visited.retain(|visited| *visited != folder);
        let next = Self::build(
            Some(bundle::library_in(&folder)),
            Some(worker),
            visited,
            self.launcher.clone(),
            SettingsConfig {
                // FFmpeg is found already.
                media_locator: None,
                ..self.config.clone()
            },
            cx,
        );
        let old = std::mem::replace(self, next);
        let Self {
            // The window.
            config,
            activation,
            frame_log,
            ratios,
            collapsed,
            tab,
            window_title,
            // Outputs, Live and the masks.
            output,
            output_extent,
            output_session,
            labels,
            live,
            live_slide,
            live_scroll,
            live_followed,
            live_message,
            live_focus,
            on_air,
            on_air_slide,
            masks,
            sent_mask,
            unmask,
            request_generation,
            presented,
            logo,
            logo_preparer,
            logo_requested,
            logo_sent,
            stage,
            alerts,
            media_backend,
            cue_preparer,
            pending_cues,
            deferred_send,
            cue_failed,
            sizing,
            size_cap,
            // Preview.
            preview,
            preview_slide,
            preview_scroll,
            preview_followed,
            views,
            font_job,
            font_task,
            // Pictures, by content and not by profile.
            backgrounds,
            slide_images,
            tile_images,
            // Entry ids go on counting, so an old one never names a new item.
            mut schedule,
            settings: old_settings,
            video,
            themes,
            profiles,
            assistant,
            ..
        } = old;
        self.config = config;
        self.activation = activation;
        self.frame_log = frame_log;
        self.ratios = ratios;
        self.collapsed = collapsed;
        self.tab = tab;
        self.window_title = window_title;
        self.output = output;
        self.output_extent = output_extent;
        self.output_session = output_session;
        self.labels = labels;
        self.live = live.map(Item::of_another_profile);
        self.live_slide = live_slide;
        self.live_scroll = live_scroll;
        self.live_followed = live_followed;
        self.live_message = live_message;
        self.live_focus = live_focus;
        self.on_air = on_air.map(Item::of_another_profile);
        self.on_air_slide = on_air_slide;
        self.masks = masks;
        self.sent_mask = sent_mask;
        self.unmask = unmask;
        self.request_generation = request_generation;
        self.presented = presented;
        self.logo = logo;
        self.logo_preparer = logo_preparer;
        self.logo_requested = logo_requested;
        self.logo_sent = logo_sent;
        self.profiles.logo_expected = self.image_worker.is_some();
        self.profiles.next_logo = self.image_worker.is_none().then_some(None);
        self.stage = stage;
        self.alerts = alerts;
        self.media_backend = media_backend;
        self.cue_preparer = cue_preparer;
        self.pending_cues = pending_cues;
        for cue in &mut self.pending_cues {
            cue.given = cue.given.clone().of_another_profile();
        }
        self.deferred_send = deferred_send;
        self.cue_failed = cue_failed;
        self.sizing = sizing;
        self.size_cap = size_cap;
        self.preview = preview.map(Item::of_another_profile);
        self.preview_slide = preview_slide;
        self.preview_scroll = preview_scroll;
        self.preview_followed = preview_followed;
        self.views = views.of_another_profile();
        self.font_job = font_job;
        self.font_task = font_task;
        self.backgrounds = backgrounds;
        self.slide_images = slide_images;
        self.tile_images = tile_images;
        schedule.clear();
        self.schedule = schedule;
        self.settings.monitors = old_settings.monitors;
        // Live output is as it was; only the start of Sela turns it on.
        self.settings.start_live = false;
        // Until the settings worker answers with the same file: the stage
        // must not show a moment of default options.
        let transitions_differ = settings.transitions != old_settings.current.transitions;
        let margins_differ = settings.screen_margins != old_settings.current.screen_margins;
        let stage_margins_differ = settings.stage.margins != old_settings.current.stage.margins;
        self.settings.current = settings;
        self.leave_scriptures(cx);
        self.settings.sync_slot();
        if transitions_differ {
            self.send_transitions();
        }
        if margins_differ {
            self.send_margins();
        }
        if stage_margins_differ {
            self.send_stage_margins();
        }
        self.video.cue_request = video.cue_request;
        self.video.take_posters(video.thumb_cache, cx);
        self.themes.thumbs = themes.thumbs;
        self.profiles.list = profiles.list;
        self.profiles.listed = profiles.listed;
        self.assistant.open = assistant.open;

        cx.default_global::<HeldProfiles>().keep(&folder);
        self.focus.clone().focus(window, cx);
        self.load_profiles(cx);
        self.remember_profile(folder, cx);
    }

    /// The next start opens this profile.
    fn remember_profile(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        let Some(registry) = cx.try_global::<ProfileRegistry>().map(|r| r.0.clone()) else {
            return;
        };
        let write = cx
            .background_executor()
            .spawn(async move { registry.set_current(&folder) });
        cx.spawn(async move |this, cx| {
            // `Gone`: opened by path and never on the list.
            if let Err(error) = write.await
                && error != registry::Error::Gone
            {
                sela::diagnostics::note(format!("profile choice not kept: {error:?}"));
                let _ = this.update(cx, |this, cx| {
                    this.schedule_message = Some(t!(Msg::ProfileNotRemembered).into());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// A logo read from the profile. After a switch the old logo stays while
    /// the audience is looking at it.
    pub(crate) fn logo_landed(&mut self, logo: Option<images::Logo>) {
        self.logo_error = None;
        if std::mem::take(&mut self.profiles.logo_expected) {
            self.profiles.next_logo = Some(logo);
        } else {
            self.profiles.next_logo = None;
            self.set_logo(logo);
        }
    }

    /// An unreadable logo keeps the one in use, unless that is the logo of
    /// the profile just left.
    pub(crate) fn logo_failed(&mut self) {
        if std::mem::take(&mut self.profiles.logo_expected) {
            self.profiles.next_logo = Some(None);
        }
    }

    pub(crate) fn take_next_logo(&mut self) -> bool {
        if self.masks.is_on(Mask::Logo) {
            return false;
        }
        let Some(logo) = self.profiles.next_logo.take() else {
            return false;
        };
        self.set_logo(logo);
        true
    }

    fn set_logo(&mut self, logo: Option<images::Logo>) {
        self.logo = logo;
        self.logo_requested = None;
        self.logo_sent = None;
    }
}

impl Item {
    /// Still shown after its profile was left: its schedule entry is gone, and
    /// a song with the same id in the new library is another document.
    pub(crate) fn of_another_profile(mut self) -> Self {
        self.entry = None;
        self.foreign = true;
        self
    }
}
