//! M1-12b switching between local profiles through the real Operator
//! (EW8-OBS-077): what the audience and Preview keep, what is swapped, and
//! that a target which cannot be opened changes nothing.
use super::*;
use crate::operator::{AutosaveSetup, Dialog, HeldProfiles, ProfileRegistry, Then};
use sela::{
    bundle::library_in,
    images,
    masks::Mask,
    profile::{LockError, ProfileLock, registry::Registry},
};
use std::path::{Path, PathBuf};

/// A default profile and "Youth", the second one on its list.
struct Two {
    _root: tempfile::TempDir,
    default: tempfile::TempDir,
    youth: PathBuf,
    registry: Registry,
}

fn two() -> Two {
    let root = tempfile::tempdir().unwrap();
    let default = tempfile::tempdir_in(root.path()).unwrap();
    let registry = Registry::beside(default.path());
    let youth = registry.create("Youth").unwrap().folder;
    Two {
        _root: root,
        default,
        youth,
        registry,
    }
}

fn save_song(library: &Path, based_on: Option<sela::storage::Version>, title: &str, words: &str) {
    Repository::open(library)
        .unwrap()
        .save_song(
            based_on,
            Song {
                masters: Default::default(),
                title: title.into(),
                authors: String::new(),
                copyright: String::new(),
                license: String::new(),
                administrator: String::new(),
                song_number: String::new(),
                variants: Vec::new(),
                sections: vec![Section {
                    elements: Default::default(),
                    id: SectionId::allocate(),
                    label: "Verse 1".into(),
                    lyrics: words.into(),
                    format: Default::default(),
                    background: None,
                }],
                master: None,
                looping: false,
            },
        )
        .unwrap();
}

/// The operator as `main` starts it on the default profile: locked, listed,
/// with autosave on.
fn start(
    cx: &mut TestAppContext,
    profiles: &Two,
    library: PathBuf,
) -> (VisualTestContext, Entity<Operator>) {
    let lock = ProfileLock::acquire(profiles.default.path()).unwrap();
    cx.update(|cx| {
        cx.default_global::<HeldProfiles>()
            .hold(profiles.default.path().to_owned(), lock);
        cx.set_global(ProfileRegistry(profiles.registry.clone()));
        cx.set_global(AutosaveSetup(sela::autosave::Config::system()));
    });
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    let count = profiles.registry.load().unwrap().list.len();
    settle(&mut cx, &operator, "catalog and list", |o| {
        !o.catalog.is_empty() && o.profile_rows() == count && o.autosave_ready()
    });
    (cx, operator)
}

/// The Profiles menu row of the profile at `index`.
fn choose(cx: &mut VisualTestContext, row: &'static str) {
    cx.simulate_keystrokes("alt-p");
    cx.run_until_parked();
    click(cx, row);
    cx.run_until_parked();
}

/// Lets a switch run until it ends either way; its bound, on the fake clock,
/// waits while the workers owe a reply.
fn finish_switch(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    let end = Instant::now() + Duration::from_secs(10);
    while operator.read_with(cx, |o, _| o.profiles.switching.is_some()) {
        assert!(Instant::now() < end, "the switch ends");
        close_step(cx, operator, Duration::from_millis(25));
    }
}

fn go_live(cx: &mut VisualTestContext, operator: &Entity<Operator>, on_screen: &str) {
    click(cx, "live-output");
    settle(cx, operator, "output connection", connected);
    settle(cx, operator, "faces resolved", |o| {
        o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(cx, "go-live");
    settle(cx, operator, "slide on screen", |o| {
        o.on_screen() == Some(on_screen)
    });
}

fn held(folder: &Path) -> bool {
    matches!(ProfileLock::acquire(folder), Err(LockError::Held))
}

#[gpui::test]
fn a_switch_keeps_the_audience_and_swaps_library_and_schedule(cx: &mut TestAppContext) {
    let profiles = two();
    save_song(
        &library_in(&profiles.youth),
        None,
        "Youth Song",
        "Young words",
    );
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    add_song(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, "schedule-item-0");
    settle(&mut cx, &operator, "entry preview", |o| {
        o.preview.as_ref().is_some_and(|p| p.entry.is_some())
    });
    go_live(&mut cx, &operator, "Signal Hymn · Verse 1");
    let sent = operator.read_with(&cx, |o, _| submitted(o));

    // Cancel stays where it was, with the edits.
    choose(&mut cx, "bar-profiles-1");
    let asks = Some(Dialog::Unsaved(Then::Switch(profiles.youth.clone())));
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), asks);
    click(&mut cx, "dialog-cancel");
    finish_switch(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        assert!(o.is_current_profile(0));
        assert_eq!(entry_titles(o), ["Signal Hymn"]);
    });

    // Don't Save switches.
    choose(&mut cx, "bar-profiles-1");
    click(&mut cx, "dialog-confirm");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "the other library", |o| {
        o.catalog.iter().map(|(_, t)| t.as_str()).eq(["Youth Song"]) && o.autosave_ready()
    });
    operator.read_with(&cx, |o, _| {
        assert!(o.is_current_profile(1) && !o.is_current_profile(0));
        assert!(o.schedule.entries().is_empty() && !o.schedule.is_dirty());
        assert_eq!(previewed(o), Some((None, "Signal Hymn")));
        assert_eq!(o.live.as_ref().unwrap().title, "Signal Hymn");
        assert_eq!(o.on_screen(), Some("Signal Hymn · Verse 1"));
        assert_eq!(submitted(o), sent, "the audience was sent nothing");
        assert_eq!(o.dialog, None);
    });
    assert!(held(profiles.default.path()) && held(&profiles.youth));
    settle(&mut cx, &operator, "the choice kept", |_| {
        profiles.registry.load().unwrap().current == profiles.youth
    });

    // Live still steps through the song of the profile that was left, and
    // the new library goes live over it.
    click(&mut cx, "live-next");
    settle(&mut cx, &operator, "chorus on screen", |o| {
        o.on_screen() == Some("Signal Hymn · Chorus")
    });
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "youth preview", |o| {
        previewed(o) == Some((None, "Youth Song"))
            && o.preview.as_ref().is_some_and(|p| p.resolved.is_some())
    });
    click(&mut cx, "go-live");
    settle(&mut cx, &operator, "youth on screen", |o| {
        o.on_screen() == Some("Youth Song · Verse 1")
    });

    // Back: the first run was marked clean, so nothing is offered.
    choose(&mut cx, "bar-profiles-0");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "the first library", |o| {
        o.catalog.len() == 1 && o.catalog[0].1 == "Signal Hymn" && o.autosave_ready()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.autosave.previous_run(), "ended cleanly");
        assert_eq!(o.dialog, None);
    });
    assert!(held(profiles.default.path()) && !held(&profiles.youth));
}

#[gpui::test]
fn a_switch_takes_the_margins_along_and_never_turns_live_output_on(cx: &mut TestAppContext) {
    use sela::{
        output_place,
        settings::{self, Settings, StageSettings},
    };
    let stage_width = |o: &Operator| stage_display::stage_extent(o).map(|extent| extent.width);
    let profiles = two();
    save_song(&library_in(&profiles.youth), None, "Youth Song", "Words");
    let margins = output_place::margins([100, 0, 0, 20]).unwrap();
    let youth = Settings {
        screen_margins: margins,
        live_on_start: true,
        stage: StageSettings {
            enabled: true,
            margins: output_place::margins([40, 0, 0, 0]).unwrap(),
            ..StageSettings::default()
        },
        ..Settings::default()
    };
    settings::save(&settings::path_in(&profiles.youth), &youth).unwrap();
    let default = Settings {
        stage: StageSettings {
            enabled: true,
            ..StageSettings::default()
        },
        ..Settings::default()
    };
    settings::save(&settings::path_in(profiles.default.path()), &default).unwrap();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    let log = profiles.default.path().join("outputs");
    std::fs::create_dir(&log).unwrap();
    operator.update(&mut cx, |o, _| {
        let launcher = stage_display::stage_launcher(vec!["apply"], log, Default::default());
        o.set_stage_launcher(launcher, true);
    });
    choose(&mut cx, "bar-profiles-1");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "the other library", |o| {
        o.settings_loaded() && o.settings.monitors.is_some() && o.autosave_ready()
    });
    assert!(operator.read_with(&cx, |o, _| o.output.is_none()));

    let inside = output_place::inside(margins, FAKE_EXTENT).1;
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "with margins", |o| {
        o.output_extent == Some(inside) && stage_width(o) == Some(600)
    });
    let session = operator.read_with(&cx, |o, _| o.output_session);
    choose(&mut cx, "bar-profiles-0");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "without them", |o| {
        o.output_extent == Some(FAKE_EXTENT) && stage_width(o) == Some(FAKE_EXTENT.width)
    });
    assert_eq!(operator.read_with(&cx, |o, _| o.output_session), session);
}

#[gpui::test]
fn the_window_takes_the_color_and_the_tabs_of_the_new_profile(cx: &mut TestAppContext) {
    use sela::settings::{self, Settings};
    let profiles = two();
    save_song(&library_in(&profiles.youth), None, "Youth Song", "Words");
    let dark = Settings {
        dark: true,
        no_scripture_tab: true,
        ..Settings::default()
    };
    settings::save(&settings::path_in(&profiles.youth), &dark).unwrap();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    click(&mut cx, "Scriptures");
    for (row, dark) in [("bar-profiles-1", true), ("bar-profiles-0", false)] {
        choose(&mut cx, row);
        finish_switch(&mut cx, &operator);
        settle(&mut cx, &operator, "settings", |o| {
            o.settings.current.dark == dark && o.autosave_ready()
        });
        assert_eq!(crate::ui::theme::is_dark(), dark);
        assert_eq!(cx.debug_bounds("Scriptures").is_none(), dark);
        assert_eq!(operator.read_with(&cx, |o, _| o.tab), 0);
    }
}

/// The renderer goes on running, so it has to learn the new profile's
/// transitions; an equal page sends nothing (the test above).
#[gpui::test]
fn the_output_learns_the_transitions_of_the_new_profile(cx: &mut TestAppContext) {
    use sela::{
        settings::{self, Settings},
        transition::Transitions,
    };
    let profiles = two();
    let cuts = Settings {
        transitions: Transitions::NONE,
        ..Settings::default()
    };
    settings::save(&settings::path_in(&profiles.youth), &cuts).unwrap();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    click(&mut cx, "song-0");
    go_live(&mut cx, &operator, "Signal Hymn · Verse 1");
    let sent = operator.read_with(&cx, |o, _| submitted(o));
    for (row, sends) in [("bar-profiles-1", 1), ("bar-profiles-0", 2)] {
        choose(&mut cx, row);
        finish_switch(&mut cx, &operator);
        settle(&mut cx, &operator, "settings and rows", |o| {
            o.settings_loaded() && o.autosave_ready() && submitted(o) >= sent + sends
        });
        operator.read_with(&cx, |o, _| {
            assert_eq!(submitted(o), sent + sends, "once, and nothing else");
            assert_eq!(o.on_screen(), Some("Signal Hymn · Verse 1"));
        });
    }
}

#[gpui::test]
fn a_target_that_cannot_be_opened_changes_nothing(cx: &mut TestAppContext) {
    let profiles = two();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    add_song(&mut cx, &operator, "Signal Hymn");
    let mut refused = |expected: &str| {
        choose(&mut cx, "bar-profiles-1");
        click(&mut cx, "dialog-confirm");
        finish_switch(&mut cx, &operator);
        operator.read_with(&cx, |o, _| {
            let message = o.schedule_message.clone().unwrap();
            assert!(message.contains(expected), "{message}");
            assert!(o.is_current_profile(0));
            assert_eq!(entry_titles(o), ["Signal Hymn"]);
            assert!(o.schedule.is_dirty());
            assert_eq!(o.catalog.len(), 1);
        });
    };

    let other = ProfileLock::acquire(&profiles.youth).unwrap();
    refused("Youth is open in another Sela");
    drop(other);

    std::fs::write(
        library_in(&profiles.youth),
        "not a database, but long enough",
    )
    .unwrap();
    refused("Youth could not be opened");
    assert!(!held(&profiles.youth), "a failed target is let go");

    std::fs::remove_dir_all(&profiles.youth).unwrap();
    refused("The folder of Youth is missing");
    assert!(!profiles.youth.exists(), "it is not made again");
    let current = profiles.registry.load().unwrap().current;
    assert_eq!(current, profiles.default.path());
}

#[gpui::test]
fn an_edit_while_the_target_opens_is_asked_about(cx: &mut TestAppContext) {
    let profiles = two();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    click(&mut cx, "song-0");
    cx.update(|window, cx| operator.update(cx, |o, cx| o.choose_profile(1, window, cx)));
    let version = operator.read_with(&cx, |o, _| o.catalog[0].0);
    operator.update(&mut cx, |o, _| {
        o.add_entry(0, version, "Signal Hymn".into())
    });
    finish_switch(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let asks = Some(Dialog::Unsaved(Then::Switch(profiles.youth.clone())));
        assert_eq!(o.dialog, asks);
        assert_eq!(entry_titles(o), ["Signal Hymn"]);
    });
}

/// The file a slide needs is in the profile that was left. Live output comes
/// on only after the switch, so nothing fitted before it can hide a miss.
#[gpui::test]
fn a_kept_preview_goes_live_with_its_own_background(cx: &mut TestAppContext) {
    let profiles = two();
    let library = library_with_background_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "preview", |o| o.preview.is_some());
    choose(&mut cx, "bar-profiles-1");
    finish_switch(&mut cx, &operator);
    operator.read_with(&cx, |o, _| assert!(o.is_current_profile(1)));
    go_live(&mut cx, &operator, "Backdrop Hymn · Verse 1");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.live_message, None, "no substitute for the image");
        assert_eq!(o.dialog, None);
    });
}

/// A restored backup has the same song ids. Edited on both sides, equal
/// versions name different words.
#[gpui::test]
fn a_song_of_the_same_version_is_loaded_from_the_new_library(cx: &mut TestAppContext) {
    let profiles = two();
    let library = profiles.default.path().join("library.sqlite");
    save_song(&library, None, "Shared", "Common words");
    std::fs::copy(&library, library_in(&profiles.youth)).unwrap();
    let version = Repository::open(&library)
        .unwrap()
        .heads(false, None)
        .unwrap()[0];
    save_song(&library, Some(version), "Shared", "Left words");
    save_song(
        &library_in(&profiles.youth),
        Some(version),
        "Shared",
        "Right words",
    );
    let shows = |words: &'static str| {
        move |o: &Operator| {
            o.preview
                .as_ref()
                .is_some_and(|p| p.slides[0].text == words)
        }
    };
    let (mut cx, operator) = start(cx, &profiles, library);
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "left words", shows("Left words"));
    let left = operator.read_with(&cx, |o, _| o.preview.as_ref().unwrap().version);
    choose(&mut cx, "bar-profiles-1");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "catalog", |o| !o.catalog.is_empty());
    assert!(operator.read_with(&cx, |o, _| shows("Left words")(o)));
    click(&mut cx, "song-0");
    settle(&mut cx, &operator, "right words", shows("Right words"));
    let right = operator.read_with(&cx, |o, _| o.preview.as_ref().unwrap().version);
    assert_eq!(left, right, "the case this test is about");
}

#[gpui::test]
fn the_logo_on_screen_stays_until_its_mask_is_off(cx: &mut TestAppContext) {
    let profiles = two();
    let logo = |folder: &Path, rgb: [u8; 3]| {
        let images = images::images_dir(folder);
        std::fs::create_dir_all(&images).unwrap();
        image::RgbImage::from_pixel(8, 8, image::Rgb(rgb))
            .save(images.join("logo.png"))
            .unwrap();
        std::fs::write(folder.join(images::LOGO_FILE), "logo.png\n").unwrap();
    };
    logo(profiles.default.path(), [200, 0, 0]);
    logo(&profiles.youth, [0, 0, 200]);
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    let shown = |o: &Operator| o.logo.as_ref().map(|logo| logo.resource.version);
    settle(&mut cx, &operator, "logo", |o| shown(o).is_some());
    let first = operator.read_with(&cx, |o, _| shown(o));
    operator.update(&mut cx, |o, _| o.toggle_mask(Mask::Logo));
    choose(&mut cx, "bar-profiles-1");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "images read", |o| !o.images.is_empty());
    assert_eq!(operator.read_with(&cx, |o, _| shown(o)), first);
    operator.update(&mut cx, |o, _| o.toggle_mask(Mask::Logo));
    settle(&mut cx, &operator, "the new logo", |o| {
        shown(o).is_some() && shown(o) != first
    });
}

#[test]
fn a_start_opens_the_chosen_profile_unless_its_folder_is_gone() {
    let profiles = two();
    let default = library_in(profiles.default.path());
    assert_eq!(crate::chosen_library(default.clone()), default);
    profiles.registry.set_current(&profiles.youth).unwrap();
    assert_eq!(
        crate::chosen_library(default.clone()),
        library_in(&profiles.youth)
    );
    std::fs::remove_dir_all(&profiles.youth).unwrap();
    assert_eq!(crate::chosen_library(default.clone()), default);
    assert!(!profiles.youth.exists());
}

/// Profiles › Profiles Manager….
fn open_manager(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    choose(cx, "bar-profiles-manager");
    assert_eq!(
        operator.read_with(cx, |o, _| o.dialog.clone()),
        Some(Dialog::Profiles)
    );
}

fn listed(registry: &Registry) -> Vec<String> {
    let list = registry.load().unwrap().list;
    list.into_iter().map(|p| p.name).collect()
}

fn refusal(cx: &VisualTestContext, operator: &Entity<Operator>) -> String {
    let message = operator.read_with(cx, |o, _| o.dialog_message.clone());
    message.expect("the manager says why")
}

fn selected(cx: &VisualTestContext, operator: &Entity<Operator>) -> usize {
    operator.read_with(cx, |o, _| o.selected_profile().unwrap())
}

#[gpui::test]
fn a_new_profile_opens_when_finished_after_asking_about_the_schedule(cx: &mut TestAppContext) {
    let profiles = two();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    add_song(&mut cx, &operator, "Signal Hymn");

    // The name offered is selected, so typing replaces it; Enter is OK.
    open_manager(&mut cx, &operator);
    click(&mut cx, "profile-new");
    cx.simulate_input("Choir");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let choir = profiles.registry.load().unwrap().list[2].clone();
    assert_eq!(choir.name, "Choir");
    let asks = Some(Dialog::Unsaved(Then::Switch(choir.folder.clone())));
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), asks);

    // Cancel stays, with the manager closed and the new profile kept.
    click(&mut cx, "dialog-cancel");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(o.is_current_profile(0));
        assert_eq!(entry_titles(o), ["Signal Hymn"]);
    });

    // Switch To asks the same way.
    open_manager(&mut cx, &operator);
    assert_eq!(selected(&cx, &operator), 0, "the open profile");
    click(&mut cx, "profile-switch");
    assert_eq!(
        operator.read_with(&cx, |o, _| o.dialog.clone()),
        Some(Dialog::Profiles),
        "Switch To does nothing on the open profile"
    );
    click(&mut cx, "profile-row-2");
    click(&mut cx, "profile-switch");
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), asks);
    click(&mut cx, "dialog-confirm");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "an empty profile", |o| {
        o.is_current_profile(2) && o.catalog.is_empty() && o.autosave_ready()
    });
    assert!(library_in(&choir.folder).is_file());
    settle(&mut cx, &operator, "the choice kept", |_| {
        profiles.registry.load().unwrap().current == choir.folder
    });
}

#[gpui::test]
fn a_profile_is_made_and_renamed_without_opening_it(cx: &mut TestAppContext) {
    let profiles = two();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    open_manager(&mut cx, &operator);
    click(&mut cx, "profile-add");
    click(&mut cx, "profile-start");
    cx.simulate_keystrokes("shift-tab");
    for (typed, expected) in [
        ("youth", "This profile name already exists"),
        ("  ", "Type a name"),
        (&*"x".repeat(61), "Use at most 60 characters"),
    ] {
        // A refused name has the focus back.
        cx.simulate_keystrokes("ctrl-a");
        cx.simulate_input(typed);
        click(&mut cx, "dialog-confirm");
        cx.run_until_parked();
        let message = refusal(&cx, &operator);
        assert!(message.contains(expected), "{typed:?}: {message}");
        assert_eq!(listed(&profiles.registry), ["Default", "Youth"]);
    }
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Choir");
    click(&mut cx, "dialog-confirm");
    cx.run_until_parked();
    assert_eq!(listed(&profiles.registry), ["Default", "Youth", "Choir"]);
    // Back on the list, with the new one selected and nothing opened.
    assert_eq!(selected(&cx, &operator), 2);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Profiles));
        assert!(o.is_current_profile(0) && o.profiles.switching.is_none());
    });

    // By keyboard: up to Youth, its Edit…, a new name. Esc on the name page
    // only leaves that page.
    cx.simulate_keystrokes("up");
    assert_eq!(selected(&cx, &operator), 1);
    click(&mut cx, "profile-edit");
    cx.simulate_input("Nobody");
    cx.simulate_keystrokes("escape");
    assert_eq!(listed(&profiles.registry)[1], "Youth");
    click(&mut cx, "profile-edit");
    cx.simulate_input("Teens");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(listed(&profiles.registry), ["Default", "Teens", "Choir"]);
    let list = profiles.registry.load().unwrap().list;
    assert_eq!(list[1].folder, profiles.youth, "the folder keeps its name");

    // The open profile can be renamed too.
    cx.simulate_keystrokes("up up");
    assert_eq!(selected(&cx, &operator), 0);
    click(&mut cx, "profile-edit");
    cx.simulate_input("Main hall");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(listed(&profiles.registry)[0], "Main hall");

    // Not one that another Sela has open.
    let other = ProfileLock::acquire(&profiles.youth).unwrap();
    click(&mut cx, "profile-row-1");
    click(&mut cx, "profile-edit");
    cx.simulate_input("Kids");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let message = refusal(&cx, &operator);
    assert!(
        message.contains("Teens is open in another Sela"),
        "{message}"
    );
    assert_eq!(listed(&profiles.registry)[1], "Teens");
    drop(other);

    cx.simulate_keystrokes("escape escape");
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
}

#[gpui::test]
fn a_deleted_profile_keeps_its_files_and_the_open_one_stays(cx: &mut TestAppContext) {
    let profiles = two();
    let choir = profiles.registry.create("Choir").unwrap().folder;
    save_song(&library_in(&profiles.youth), None, "Youth Song", "Words");
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    open_manager(&mut cx, &operator);
    click(&mut cx, "profile-delete");
    assert!(refusal(&cx, &operator).contains("Default is open"));

    // Another Sela has it open.
    let other = ProfileLock::acquire(&choir).unwrap();
    click(&mut cx, "profile-row-2");
    click(&mut cx, "profile-delete");
    click(&mut cx, "dialog-confirm");
    cx.run_until_parked();
    assert!(refusal(&cx, &operator).contains("Choir is open in another Sela"));
    drop(other);
    cx.simulate_keystrokes("escape");

    // Enter on the question is No.
    click(&mut cx, "profile-row-1");
    click(&mut cx, "profile-delete");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(listed(&profiles.registry).len(), 3);
    click(&mut cx, "profile-delete");
    click(&mut cx, "dialog-confirm");
    cx.run_until_parked();
    assert_eq!(listed(&profiles.registry), ["Default", "Choir"]);
    assert_eq!(selected(&cx, &operator), 0);
    let kept = Repository::open(&library_in(&profiles.youth)).unwrap();
    assert_eq!(kept.catalog(None).unwrap().len(), 1);
    drop(kept);

    // The profile this run started with is held until Sela ends.
    click(&mut cx, "profile-row-1");
    click(&mut cx, "profile-switch");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "Choir", |o| {
        o.is_current_profile(1) && o.autosave_ready()
    });
    open_manager(&mut cx, &operator);
    click(&mut cx, "profile-row-0");
    click(&mut cx, "profile-delete");
    assert!(refusal(&cx, &operator).contains("Restart Sela"));

    // With one profile left − does nothing.
    let kept = profiles.registry.load().unwrap().list[0].folder.clone();
    drop(cx.update(|_, cx| std::mem::take(cx.default_global::<HeldProfiles>())));
    // A process that another test starts just now has the lock until it runs.
    let end = Instant::now() + Duration::from_secs(10);
    while let Err(error) = profiles
        .registry
        .remove(&kept, std::slice::from_ref(&choir))
    {
        assert!(Instant::now() < end, "{error:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
    cx.simulate_keystrokes("escape");
    open_manager(&mut cx, &operator);
    click(&mut cx, "profile-delete");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.profile_rows(), 1);
        assert_eq!(o.dialog_message, None);
    });
    assert!(cx.debug_bounds("dialog-confirm").is_none(), "not asked");
}

#[gpui::test]
fn a_restored_backup_is_on_the_list_and_opens_from_the_menu(cx: &mut TestAppContext) {
    let profiles = two();
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    let usb = tempfile::tempdir().unwrap();
    let backup = usb.path().join("Church.selabackup");
    sela::bundle::backup_profile(
        profiles.default.path(),
        &backup,
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    choose(&mut cx, "bar-profiles-restore");
    cx.simulate_path_prompt_response(move |_| Some(vec![backup]));
    cx.run_until_parked();
    let folder = usb.path().join("Youth");
    let chosen = folder.clone();
    cx.simulate_new_path_selection(move |_| Some(chosen));
    settle(&mut cx, &operator, "restored", |o| {
        o.bundles.view.as_ref().is_some_and(|view| !view.working)
    });
    let lines = operator.read_with(&cx, |o, _| o.bundles.view.as_ref().unwrap().lines.clone());
    assert!(
        lines.iter().any(|(l, _)| l.contains("choose “Youth (2)”")),
        "{lines:?}"
    );
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("alt-p");
    settle(&mut cx, &operator, "on the menu", |o| o.profile_rows() == 3);
    click(&mut cx, "bar-profiles-2");
    finish_switch(&mut cx, &operator);
    settle(&mut cx, &operator, "the restored library", |o| {
        o.profile_at(2).is_some_and(|p| p.folder == folder)
            && o.is_current_profile(2)
            && o.catalog.len() == 1
    });
}

/// Words of an item that are not stored belong to the profile being left, also
/// when they are typed while the other one opens.
#[gpui::test]
fn words_in_an_items_editor_hold_the_switch(cx: &mut TestAppContext) {
    use super::item_edit::{DISCARD, edit, press, retitle};
    let profiles = two();
    save_song(
        &library_in(&profiles.youth),
        None,
        "Youth Song",
        "Young words",
    );
    let library = library_with_song(&profiles.default);
    let (mut cx, operator) = start(cx, &profiles, library);
    add_song(&mut cx, &operator, "Signal Hymn");
    let file = profiles.default.path().join("Sunday.selaschedule");
    operator.update(&mut cx, |o, _| o.begin_save(file, None));
    settle(&mut cx, &operator, "saved", |o| !o.schedule.is_dirty());
    let (mut editor_cx, editor) = edit(&mut cx, &operator, 0);
    let switch = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| operator.update(cx, |o, cx| o.choose_profile(1, window, cx)));
    };
    switch(&mut cx);
    retitle(&mut editor_cx, &editor, "Typed");
    finish_switch(&mut cx, &operator);
    assert!(operator.read_with(&cx, |o, _| o.is_current_profile(0)));
    assert!(cx.read(crate::song_library::editor_prompt_open));
    press(&mut editor_cx, &editor, DISCARD);
    cx.run_until_parked();

    // An editor without changes closes with the Schedule it belongs to.
    edit(&mut cx, &operator, 0);
    switch(&mut cx);
    finish_switch(&mut cx, &operator);
    assert!(operator.read_with(&cx, |o, _| o.is_current_profile(1)));
    cx.run_until_parked();
    assert!(super::editor_windows(&cx).is_empty());
}

/// Profiles › Utilities. The Schedule keeps the look its items have.
#[gpui::test]
fn utilities_reset_songs_and_make_the_search_and_the_pictures_again(cx: &mut TestAppContext) {
    use super::item_look::{behind, navy, open_with, rest, show};
    let (mut cx, operator, _dir) = open_with(cx, "apply", |_| {}, Some(navy().id));
    show(&mut cx, &operator, "schedule-item-0");
    let look = |cx: &mut VisualTestContext| operator.read_with(cx, |o, _| behind(o)[0].clone());
    assert_eq!(look(&mut cx), "navy");
    let choose = |cx: &mut VisualTestContext, row: &'static str| {
        click(cx, "bar-profiles");
        click(cx, row);
        cx.run_until_parked();
    };
    let hymn = song_row(&mut cx, &operator, "Signal Hymn");
    click(&mut cx, hymn);
    rest(&mut cx, &operator);
    assert_eq!(look(&mut cx), "navy");
    let said = |o: &Operator| {
        let shown = o.dialog == Some(Dialog::Bundle);
        let view = o.bundles.view.as_ref().filter(|_| shown);
        view.map(|view| view.lines.clone())
    };
    for (answer, after) in [("dialog-cancel", "navy"), ("dialog-confirm", "black")] {
        choose(&mut cx, "bar-profiles-reset-songs");
        assert_eq!(
            operator.read_with(&cx, |o, _| o.dialog.clone()),
            Some(Dialog::ResetSongs)
        );
        click(&mut cx, answer);
        if answer == "dialog-confirm" {
            assert!(
                operator.read_with(&cx, |o, _| o.schedule_busy()),
                "nothing is saved now"
            );
            settle(&mut cx, &operator, "reset", |o| said(o).is_some());
            let lines = operator.read_with(&cx, |o, _| said(o)).unwrap();
            assert!(
                !lines[0].1 && lines[0].0.starts_with("Songs changed: 1."),
                "{lines:?}"
            );
            click(&mut cx, "dialog-cancel");
        }
        rest(&mut cx, &operator);
        settle(&mut cx, &operator, answer, |o| behind(o)[0] == after);
    }
    // The second one was never shown before.
    for item in ["schedule-item-0", "schedule-item-1"] {
        show(&mut cx, &operator, item);
        assert_eq!(look(&mut cx), "navy", "{item}");
    }

    for (row, line) in [
        ("bar-profiles-rebuild-search", "Songs in the search: 2."),
        (
            "bar-profiles-clear-thumbnails",
            "The small pictures are being made again.",
        ),
    ] {
        choose(&mut cx, row);
        settle(&mut cx, &operator, row, |o| {
            said(o).is_some_and(|lines| lines[0].0.starts_with(line))
        });
        click(&mut cx, "dialog-cancel");
    }
    // A window would take the keys of the service.
    click(&mut cx, "live-output");
    settle(&mut cx, &operator, "output", connected);
    choose(&mut cx, "bar-profiles-rebuild-search");
    settle(&mut cx, &operator, "said", |o| {
        let line = o.schedule_message.as_deref();
        line == Some("Songs in the search: 2.")
    });
    assert_eq!(operator.read_with(&cx, |o, _| o.dialog.clone()), None);
}
