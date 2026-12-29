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
                title: title.into(),
                authors: String::new(),
                copyright: String::new(),
                license: String::new(),
                administrator: String::new(),
                song_number: String::new(),
                variants: Vec::new(),
                sections: vec![Section {
                    id: SectionId::allocate(),
                    label: "Verse 1".into(),
                    lyrics: words.into(),
                    format: Default::default(),
                    background: None,
                }],
                master: None,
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
    settle(&mut cx, &operator, "catalog and list", |o| {
        !o.catalog.is_empty() && o.profile_rows() == 2 && o.autosave_ready()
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
