//! M5-05 in the real Operator: Help › Troubleshooting Logs previews the
//! support report and saves those same bytes. The native Save dialog is
//! GPUI's simulated prompt.
use super::*;
use crate::operator::Dialog;
use sela::diagnostics::{LOG_DIR, LOG_FILE, PANIC_FILE};

fn open_report(cx: &mut VisualTestContext, operator: &Entity<Operator>) {
    cx.simulate_keystrokes("alt-h");
    click(cx, "bar-help-logs");
    settle(cx, operator, "report read", |o| {
        o.diagnostics_text().is_some()
    });
    cx.run_until_parked();
}

fn profile_with_logs(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let library = dir.path().join("library.sqlite");
    let logs = dir.path().join(LOG_DIR);
    std::fs::create_dir_all(&logs).unwrap();
    let line = format!(
        "opened {}",
        dir.path().join("Resources/rahasia.png").display()
    );
    std::fs::write(logs.join(LOG_FILE), format!("{line}\nplain event\n")).unwrap();
    std::fs::write(logs.join("audience.log"), "audience monitor \"DISPLAY6\"\n").unwrap();
    std::fs::write(logs.join(PANIC_FILE), "location: src/x.rs:1:1\n").unwrap();
    library
}

#[gpui::test]
fn the_report_is_previewed_and_saved_as_the_same_bytes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let library = profile_with_logs(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    open_report(&mut cx, &operator);
    assert!(cx.debug_bounds("diagnostics-preview").is_some());
    let shown = operator.read_with(&cx, |o, _| o.diagnostics_text().unwrap().to_owned());
    for wanted in [
        "plain event",
        "audience monitor",
        "== Last panic ==",
        "output audience: off",
    ] {
        assert!(shown.contains(wanted), "{wanted}\n{shown}");
    }
    assert!(!shown.contains("rahasia"), "{shown}");
    let profile = dir.path().display().to_string();
    assert!(!shown.contains(&profile), "{shown}");

    click(&mut cx, "dialog-confirm");
    assert!(cx.did_prompt_for_new_path(), "the native Save dialog");
    let typed = out.path().join("report");
    cx.simulate_new_path_selection(move |_| Some(typed));
    settle(&mut cx, &operator, "report saved", |_| {
        out.path().join("report.txt").exists()
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("diagnostics-saved").is_some());
    let saved = std::fs::read_to_string(out.path().join("report.txt")).unwrap();
    assert_eq!(saved, shown);
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Diagnostics), "stays open to review");
    });
}

#[gpui::test]
fn a_report_that_cannot_be_saved_says_why_and_keeps_the_dialog(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = profile_with_logs(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    open_report(&mut cx, &operator);
    click(&mut cx, "dialog-confirm");
    let missing = dir.path().join("no-such-folder").join("report.txt");
    cx.simulate_new_path_selection(move |_| Some(missing));
    settle(&mut cx, &operator, "save error", |o| {
        o.dialog_message.is_some()
    });
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Diagnostics));
        let message = o.dialog_message.as_deref().unwrap();
        assert!(message.contains("report.txt"), "{message}");
    });
    assert!(cx.debug_bounds("diagnostics-saved").is_none());
}

#[gpui::test]
fn help_about_shows_the_legal_notices_and_esc_closes_it(cx: &mut TestAppContext) {
    let (mut cx, operator, _) = with_library(cx, None, "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    cx.simulate_keystrokes("alt-h");
    click(&mut cx, "bar-help-about");
    assert!(cx.debug_bounds("about-text").is_some());
    operator.read_with(&cx, |o, _| assert_eq!(o.dialog, Some(Dialog::About)));
    assert!(cx.debug_bounds("dialog-confirm").is_none(), "only Close");
    cx.simulate_keystrokes("escape");
    operator.read_with(&cx, |o, _| assert_eq!(o.dialog, None));
}

#[gpui::test]
fn the_report_opens_without_a_profile_and_esc_closes_it(cx: &mut TestAppContext) {
    let (mut cx, operator, _) = with_library(cx, None, "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    open_report(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let text = o.diagnostics_text().unwrap();
        assert!(text.contains("previous run: unknown"), "{text}");
    });
    cx.simulate_keystrokes("escape");
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, None);
        assert!(o.diagnostics_text().is_none(), "the text is not kept");
    });
}

#[gpui::test]
fn page_keys_scroll_the_preview_and_never_reach_the_show_controls(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = profile_with_logs(&dir);
    let lines: String = (0..300)
        .map(|index| {
            format!(
                "event {index}
"
            )
        })
        .collect();
    std::fs::write(dir.path().join(LOG_DIR).join(LOG_FILE), lines).unwrap();
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    open_report(&mut cx, &operator);
    cx.simulate_keystrokes("pagedown pagedown");
    let top = operator.read_with(&cx, |o, _| o.diagnostics_top());
    assert!(top > 20, "{top}");
    cx.simulate_keystrokes("pageup");
    assert!(operator.read_with(&cx, |o, _| o.diagnostics_top()) < top);
    for _ in 0..40 {
        cx.simulate_keystrokes("pagedown");
    }
    let end = operator.read_with(&cx, |o, _| o.diagnostics_top());
    cx.simulate_keystrokes("pageup");
    assert!(
        operator.read_with(&cx, |o, _| o.diagnostics_top()) < end,
        "one press from the end"
    );
    operator.read_with(&cx, |o, _| {
        assert_eq!(o.dialog, Some(Dialog::Diagnostics));
        assert_eq!(o.on_screen(), None);
    });
}

/// The report has no field for content, so a song in the schedule stays out.
#[gpui::test]
fn library_content_stays_out_of_the_report(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let library = library_with_song(&dir);
    profile_with_logs(&dir);
    let (mut cx, operator, _) = with_library(cx, Some(library), "apply");
    cx.simulate_resize(size(px(1280.), px(800.)));
    settle(&mut cx, &operator, "catalog", |o| o.catalog.len() == 1);
    add_song(&mut cx, &operator, "Signal Hymn");
    open_report(&mut cx, &operator);
    operator.read_with(&cx, |o, _| {
        let text = o.diagnostics_text().unwrap();
        assert!(!text.contains("Signal Hymn"), "{text}");
        assert!(!text.contains("original line"), "{text}");
    });
}
