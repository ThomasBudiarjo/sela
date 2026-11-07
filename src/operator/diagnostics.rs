//! Help › Troubleshooting Logs (M5-05): the support report, previewed exactly
//! as it would be saved. The logs are read and redacted off the UI thread.
//! Policy: docs/diagnostics.md.

use super::*;
use sela::diagnostics::{self, Evidence, LOG_DIR, OutputState, Redaction, Snapshot};

const PREVIEW_H: f32 = 320.;
const PREVIEW_ROW_H: f32 = 18.;

#[derive(Default)]
pub(crate) struct DiagnosticsView {
    /// The report, once read; the preview's lines are cut from it.
    text: Option<Arc<str>>,
    lines: Vec<SharedString>,
    scroll: UniformListScrollHandle,
    /// First line Page Up/Down last scrolled to.
    top: usize,
    loading: Option<Task<()>>,
    saving: Option<Task<()>>,
    saved: Option<String>,
}

impl DiagnosticsView {
    fn show(&mut self, text: String) {
        self.lines = text.lines().map(|l| l.to_owned().into()).collect();
        self.text = Some(text.into());
        self.loading = None;
    }
}

impl Operator {
    pub(crate) fn open_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_dialog(Dialog::Diagnostics, window, cx);
        let snapshot = self.diagnostics_snapshot(cx);
        let profile = self.profile.clone();
        let read = cx.background_executor().spawn(async move {
            let evidence = profile
                .as_ref()
                .map(|profile| Evidence::read(&profile.join(LOG_DIR)))
                .unwrap_or_default();
            let redaction = Redaction::system(profile.as_deref());
            diagnostics::support_text(&snapshot, &evidence, &redaction)
        });
        self.diagnostics = DiagnosticsView {
            loading: Some(cx.spawn(async move |this, cx| {
                let text = read.await;
                let _ = this.update(cx, |this, cx| {
                    this.diagnostics.show(text);
                    cx.notify();
                });
            })),
            ..Default::default()
        };
    }

    /// The report is read: Save Report… has something to save.
    pub(crate) fn diagnostics_ready(&self) -> bool {
        self.diagnostics.text.is_some()
    }

    /// Page Up/Down: the buttons hold focus, so the keys reach the preview
    /// through the dialog. Does nothing in any other dialog.
    pub(crate) fn scroll_report(&mut self, down: bool, cx: &mut Context<Self>) {
        let view = &mut self.diagnostics;
        let page = (PREVIEW_H / PREVIEW_ROW_H) as usize - 1;
        let last = view.lines.len().saturating_sub(page);
        view.top = if down {
            (view.top + page).min(last)
        } else {
            view.top.saturating_sub(page)
        };
        view.scroll.scroll_to_item(view.top, ScrollStrategy::Top);
        cx.notify();
    }

    /// State only: this runs on the UI thread and touches no file.
    fn diagnostics_snapshot(&self, cx: &App) -> Snapshot {
        let output = |name, supervisor: Option<&Supervisor>| OutputState {
            name,
            state: supervisor.map_or("off".into(), |output| {
                format!("{:?} {:?}", output.status(), output.counters())
            }),
        };
        Snapshot {
            version: env!("CARGO_PKG_VERSION").into(),
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
            displays: cx
                .displays()
                .iter()
                .map(|display| {
                    let bounds = display.bounds();
                    format!(
                        "{}x{} at {},{}",
                        f32::from(bounds.size.width),
                        f32::from(bounds.size.height),
                        f32::from(bounds.origin.x),
                        f32::from(bounds.origin.y)
                    )
                })
                .collect(),
            outputs: vec![
                output("audience", self.output.as_ref()),
                output("stage", self.stage.output.as_ref()),
            ],
            media: format!("{:?}", self.media_backend.availability),
            autosave: format!("{:?}", self.autosave.health),
            previous_run: self.autosave.previous_run().into(),
            log: diagnostics::health(),
        }
    }

    /// Save Report…: the native dialog, then the file on a background thread.
    pub(crate) fn prompt_support_report(&mut self, cx: &mut Context<Self>) {
        let view = &self.diagnostics;
        let Some(text) = view.text.clone() else {
            return;
        };
        if view.saving.is_some() || self.file_prompt.is_some() {
            return;
        }
        let suggested = format!(
            "sela-support-{}.txt",
            chrono::Local::now().format("%Y-%m-%d")
        );
        let picked = cx.prompt_for_new_path(&self.backup_dir(), Some(&suggested));
        self.file_prompt = Some(cx.spawn(async move |this, cx| {
            let picked = picked.await;
            let _ = this.update(cx, |this, cx| {
                this.finish_file_prompt();
                if let Ok(Ok(Some(path))) = picked {
                    this.save_support_report(path, text, cx);
                }
                cx.notify();
            });
        }));
    }

    fn save_support_report(&mut self, path: PathBuf, text: Arc<str>, cx: &mut Context<Self>) {
        let path = sela::bundle::with_extension(&path, "txt");
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let write = cx
            .background_executor()
            .spawn(async move { diagnostics::save_report(&path, &text) });
        self.diagnostics.saved = None;
        self.dialog_message = None;
        self.diagnostics.saving = Some(cx.spawn(async move |this, cx| {
            let written = write.await;
            let _ = this.update(cx, |this, cx| {
                this.diagnostics.saving = None;
                match written {
                    Ok(()) => this.diagnostics.saved = Some(t!(Msg::DiagnosticsSaved, name = name)),
                    Err(error) => {
                        diagnostics::note(format!("support report not saved: {}", error.kind()));
                        this.dialog_message = Some(t!(
                            Msg::DiagnosticsSaveFailed,
                            name = name,
                            error = error.to_string()
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn diagnostics_body(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let view = &self.diagnostics;
        let note = div()
            .text_size(px(TEXT_SMALL))
            .text_color(rgb(MUTED))
            .child(t!(Msg::DiagnosticsNote));
        let preview = if view.text.is_none() {
            div()
                .text_color(rgb(MUTED))
                .child(t!(Msg::DiagnosticsLoading))
                .into_any_element()
        } else {
            uniform_list(
                "diagnostics-lines",
                view.lines.len(),
                cx.processor(|this, range: Range<usize>, _, _| {
                    this.diagnostics.lines[range]
                        .iter()
                        .map(|line| {
                            div()
                                .h(px(PREVIEW_ROW_H))
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .child(line.clone())
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&view.scroll)
            .size_full()
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(DIALOG_GAP))
            .child(note)
            .child(
                div()
                    .id("diagnostics-preview")
                    .debug_selector(|| "diagnostics-preview".into())
                    .role(Role::Document)
                    .aria_label(t!(Msg::DiagnosticsPreview))
                    .accessibility_id("diagnostics-preview")
                    .h(px(PREVIEW_H))
                    .p_2()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(CHROME))
                    .text_size(px(TEXT_SMALL))
                    .child(preview),
            )
            .children(view.saved.clone().map(|saved| {
                div()
                    .debug_selector(|| "diagnostics-saved".into())
                    .text_size(px(TEXT_SMALL))
                    .text_color(rgb(MUTED))
                    .child(saved)
            }))
            .into_any_element()
    }
}

#[cfg(test)]
impl Operator {
    pub(crate) fn diagnostics_text(&self) -> Option<&str> {
        self.diagnostics.text.as_deref()
    }

    pub(crate) fn diagnostics_top(&self) -> usize {
        self.diagnostics.top
    }
}
