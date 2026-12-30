//! Tools that act through the operator window: its Schedule, Preview, Live
//! and every menu command and button. They call the same functions as the
//! mouse and keyboard, so the same rules hold: cues are prepared first and
//! Live shows what the renderer acknowledged.
use super::super::*;
use crate::operator::{controls::Control, schedule_files::Opens};
use sela::assistant::{Tool, library::unhex};
use serde_json::{Value, json};

/// How a call stands after a step.
pub(super) enum Step {
    /// Something it needs is still loading: ask again on the next poll.
    Wait,
    /// Done; answer with the state once Preview and Live have settled.
    Settle,
    Done(Result<String, String>),
}

fn fail(message: impl Into<String>) -> Step {
    Step::Done(Err(message.into()))
}

pub(super) fn tools() -> Vec<Tool> {
    let tool = |name, description: &str, properties: Value, required: &[&str]| Tool {
        name,
        description: description.into(),
        schema: json!({ "type": "object", "properties": properties, "required": required }),
    };
    let item = json!({ "type": "integer", "description": "A Schedule item's number, from 1" });
    let slide = json!({ "type": "integer", "description": "A slide number, from 1" });
    vec![
        tool(
            "get_state",
            "What the operator sees now: the Schedule, Preview, Live, what the congregation \
             sees, the masks, messages and any open dialog.",
            json!({}),
            &[],
        ),
        tool(
            "schedule_add",
            "Adds library songs to the Schedule, at the end or before item `before`.",
            json!({ "song_ids": { "type": "array", "items": { "type": "string" } },
                    "before": item }),
            &["song_ids"],
        ),
        tool(
            "schedule_edit",
            "Moves an item so that it becomes number `to`, or removes it. Live does not change.",
            json!({ "action": { "type": "string", "enum": ["move", "remove"] }, "item": item,
                    "to": item }),
            &["action", "item"],
        ),
        tool(
            "update_schedule_songs",
            "Brings every Schedule item to the current version of its song after edits.",
            json!({}),
            &[],
        ),
        tool(
            "schedule_file",
            "Saves the Schedule, opens a schedule file, or starts a new empty Schedule. \
             `path` is a full path; saving without one uses the current file, or `name` in the \
             profile's Schedules folder. Opening and new refuse while changes are unsaved, \
             unless `discard` is true.",
            json!({ "action": { "type": "string", "enum": ["save", "open", "new"] },
                    "path": { "type": "string" }, "name": { "type": "string" },
                    "discard": { "type": "boolean" } }),
            &["action"],
        ),
        tool(
            "show_in_preview",
            "Shows a library song or a Schedule item in Preview, at a slide.",
            json!({ "song_id": { "type": "string" }, "item": item, "slide": slide }),
            &[],
        ),
        tool(
            "go_live",
            "Sends a song, a Schedule item, or what is in Preview to the congregation, at a \
             slide. Live output must be on.",
            json!({ "song_id": { "type": "string" }, "item": item, "slide": slide }),
            &[],
        ),
        tool(
            "live_slide",
            "Changes the slide of what is live.",
            json!({ "slide": slide,
                    "step": { "type": "string", "enum": ["next", "previous"] } }),
            &[],
        ),
        tool(
            "set_output",
            "Turns Live output, Black, Clear (hides the text) or Logo on or off. Only the \
             given fields change.",
            json!({ "live_output": { "type": "boolean" }, "black": { "type": "boolean" },
                    "clear": { "type": "boolean" }, "logo": { "type": "boolean" } }),
            &[],
        ),
        tool(
            "show_scripture",
            "Looks up a Bible passage such as \"John 3:16-18\" in an installed translation and \
             shows it in Preview; `add_to_schedule` also adds it to the Schedule.",
            json!({ "reference": { "type": "string" },
                    "translation": { "type": "string", "description": "Such as KJV or WEB" },
                    "add_to_schedule": { "type": "boolean" } }),
            &["reference"],
        ),
        tool(
            "list_commands",
            "Every menu command and button of Sela with its id, for run_command.",
            json!({}),
            &[],
        ),
        tool(
            "run_command",
            "Runs a menu command or presses a button by its id. Use it for what has no tool of \
             its own. Commands that open a file window need the operator to choose the file.",
            json!({ "command": { "type": "string" } }),
            &["command"],
        ),
    ]
}

/// What a tool the window runs is waiting for between polls.
#[derive(Default)]
pub(super) struct Progress {
    started: bool,
}

impl Operator {
    pub(super) fn screen_step(
        &mut self,
        name: &str,
        input: &Value,
        progress: &mut Progress,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Step {
        match name {
            "get_state" => Step::Done(Ok(self.state_text())),
            "schedule_add" => self.tool_schedule_add(input),
            "schedule_edit" => self.tool_schedule_edit(input),
            "update_schedule_songs" => {
                if self.catalog_loading() {
                    return Step::Wait;
                }
                let mut changed = 0;
                for (entry, _, head) in update_items::outdated(&self.schedule, &self.catalog) {
                    let found = self.catalog.iter().find(|(v, _)| *v == head).cloned();
                    if let Some((_, title)) = found
                        && self.schedule.set_version(entry, head, title)
                    {
                        changed += 1;
                        if self.selected_entry == Some(entry) {
                            self.selected_song = Some(head);
                        }
                    }
                }
                Step::Done(Ok(json!({ "updated_items": changed }).to_string()))
            }
            "schedule_file" => self.tool_schedule_file(input, progress, cx),
            "show_in_preview" => match self.tool_preview(input, progress, cx) {
                Ok(true) => Step::Settle,
                Ok(false) => Step::Wait,
                Err(problem) => fail(problem),
            },
            "go_live" => {
                if self.output.is_none() {
                    return fail("Live output is off; turn it on with set_output first");
                }
                match self.tool_preview(input, progress, cx) {
                    Ok(true) if self.preview.is_none() => fail("there is nothing in Preview"),
                    Ok(true) => {
                        self.go_live_requested();
                        Step::Settle
                    }
                    Ok(false) => Step::Wait,
                    Err(problem) => fail(problem),
                }
            }
            "live_slide" => {
                let Some(count) = self.live.as_ref().map(|live| live.slides.len()) else {
                    return fail("nothing is live");
                };
                match (input["slide"].as_u64(), input["step"].as_str()) {
                    (Some(n), _) if n >= 1 && n <= count as u64 => {
                        self.click_live(n as usize - 1, false)
                    }
                    (Some(n), _) => return fail(format!("there is no slide {n}, only {count}")),
                    (None, Some("next")) => self.step_live(true),
                    (None, Some("previous")) => self.step_live(false),
                    _ => return fail("give slide or step"),
                }
                Step::Settle
            }
            "set_output" => {
                if let Some(on) = input["live_output"].as_bool()
                    && on != self.output.is_some()
                {
                    self.toggle_output();
                }
                for (field, mask) in [
                    ("black", Mask::Black),
                    ("clear", Mask::Clear),
                    ("logo", Mask::Logo),
                ] {
                    if let Some(on) = input[field].as_bool()
                        && on != self.masks.is_on(mask)
                    {
                        self.toggle_mask(mask);
                    }
                }
                Step::Settle
            }
            "show_scripture" => self.tool_scripture(input, progress, cx),
            "list_commands" => Step::Done(Ok(self.commands_text())),
            "run_command" => {
                let Some(id) = input["command"].as_str() else {
                    return fail("command is missing");
                };
                if let Some(control) = commands().find(|c| format!("{c:?}") == id) {
                    self.activate(control, window, cx);
                    return Step::Settle;
                }
                match menus::commands(self).into_iter().find(|c| c.id == id) {
                    None => fail(format!("there is no command {id:?}; see list_commands")),
                    Some(command) if !command.enabled => fail("that command is not available now"),
                    Some(command) => {
                        self.choose_bar_item(command.item, window, cx);
                        Step::Settle
                    }
                }
            }
            other => fail(format!("there is no tool named {other:?}")),
        }
    }

    fn catalog_loading(&self) -> bool {
        self.catalog_stale || matches!(self.request, Some(Request::Catalog))
    }

    /// `Ok(None)`: the list is being read again and may yet hold it.
    fn library_song(&self, id: &Value) -> Result<Option<(Version, String)>, String> {
        let text = id.as_str().unwrap_or("");
        let missing = || format!("there is no song {text:?}");
        let id = unhex(text).ok_or_else(missing)?;
        match self.catalog.iter().find(|(v, _)| v.id.0 == id) {
            Some(found) => Ok(Some(found.clone())),
            None if self.catalog_loading() => Ok(None),
            None => Err(missing()),
        }
    }

    fn item(&self, number: &Value) -> Result<EntryId, String> {
        let entries = self.schedule.entries();
        number
            .as_u64()
            .and_then(|n| entries.get((n as usize).checked_sub(1)?))
            .map(|entry| entry.id)
            .ok_or_else(|| {
                format!(
                    "there is no item {number}; the Schedule has {}",
                    entries.len()
                )
            })
    }

    fn tool_schedule_add(&mut self, input: &Value) -> Step {
        let mut songs = Vec::new();
        for id in input["song_ids"].as_array().into_iter().flatten() {
            match self.library_song(id) {
                Ok(Some(song)) => songs.push(song),
                Ok(None) => return Step::Wait,
                Err(problem) => return fail(problem),
            }
        }
        let count = self.schedule.entries().len();
        let at = match input["before"].as_u64() {
            Some(n) => (n as usize).saturating_sub(1).min(count),
            None => count,
        };
        if songs.is_empty() {
            return fail("song_ids is empty");
        }
        if count + songs.len() > MAX_ITEMS {
            return fail(format!("the Schedule holds at most {MAX_ITEMS} items"));
        }
        for (at, (version, title)) in (at..).zip(songs) {
            self.add_entry(at, version, title);
        }
        Step::Done(Ok(self.state_text()))
    }

    fn tool_schedule_edit(&mut self, input: &Value) -> Step {
        let id = match self.item(&input["item"]) {
            Ok(id) => id,
            Err(problem) => return fail(problem),
        };
        match input["action"].as_str() {
            Some("remove") => self.remove_entry(id),
            Some("move") => {
                let Some(to) = input["to"].as_u64().filter(|to| *to >= 1) else {
                    return fail("to is missing");
                };
                let last = self.schedule.entries().len() - 1;
                self.schedule.move_to(id, (to as usize - 1).min(last));
            }
            _ => return fail("action is move or remove"),
        }
        Step::Done(Ok(self.state_text()))
    }

    fn tool_schedule_file(
        &mut self,
        input: &Value,
        progress: &mut Progress,
        cx: &mut Context<Self>,
    ) -> Step {
        if progress.started {
            if self.schedule_busy() {
                return Step::Wait;
            }
            // The outcome is the Schedule's own message and file name.
            return Step::Done(Ok(self.state_text()));
        }
        if self.schedule_busy() {
            return Step::Wait;
        }
        let action = input["action"].as_str().unwrap_or("");
        let path = input["path"].as_str().map(PathBuf::from);
        if path.as_ref().is_some_and(|path| !path.is_absolute()) {
            return fail("path must be a full path");
        }
        if action != "save" && self.schedule.is_dirty() && input["discard"] != true {
            return fail("the Schedule has unsaved changes: save it first, or pass discard");
        }
        if action != "save" && self.item_words_wait(cx) {
            return fail("an item is still being edited: the operator is asked to save it first");
        }
        match action {
            "save" => {
                let named = || {
                    let name = input["name"].as_str()?.trim();
                    let plain = !name.is_empty() && !name.contains(['/', '\\', ':']);
                    let folder = self.profile.as_ref()?.join("Schedules");
                    plain.then(|| folder.join(name))
                };
                let current = || self.schedule.path().map(Path::to_path_buf);
                let Some(path) = path.or_else(named).or_else(current) else {
                    return fail("a new Schedule needs a name or path");
                };
                if let Some(folder) = path.parent() {
                    // One folder of the profile, once; the write itself is
                    // on the file thread.
                    let _ = std::fs::create_dir_all(folder);
                }
                self.begin_save(sela::schedule_file::with_extension(&path), None);
            }
            "open" => match path {
                Some(path) if sela::bundle::is_bundle(&path) => {
                    self.begin_package_open(path, Opens::Alone)
                }
                Some(path) => self.open_recent(path),
                None => return fail("path is missing"),
            },
            "new" => self.clear_schedule(cx),
            _ => return fail("action is save, open or new"),
        }
        progress.started = true;
        Step::Wait
    }

    /// Puts what `input` names in Preview, at its slide. `Ok(true)` once it is
    /// there and can go live.
    fn tool_preview(
        &mut self,
        input: &Value,
        progress: &mut Progress,
        cx: &mut Context<Self>,
    ) -> Result<bool, String> {
        let entry = match input.get("item").filter(|item| !item.is_null()) {
            Some(number) if !progress.started => Some(self.item(number)?),
            Some(_) => self.selected_entry,
            None => None,
        };
        let song = match input
            .get("song_id")
            .filter(|id| entry.is_none() && !id.is_null())
        {
            Some(id) => match self.library_song(id)? {
                Some((version, _)) => Some(version),
                None => return Ok(false),
            },
            None => None,
        };
        if !progress.started {
            progress.started = true;
            if let Some(id) = entry {
                self.select_entry(id);
            } else if let Some(version) = song {
                self.select_song_version(version, cx);
            }
        }
        let shown = match &self.preview {
            Some(shown) => {
                shown.resolved.is_some()
                    && (entry.is_none() || shown.entry == entry)
                    && song.is_none_or(|v| {
                        shown.version == v && shown.entry.is_none() && !shown.foreign
                    })
            }
            None => entry.is_none() && song.is_none(),
        };
        if !shown {
            return Ok(false);
        }
        if let Some(n) = input["slide"].as_u64() {
            let count = self.preview.as_ref().map_or(0, |item| item.slides.len());
            if n == 0 || n > count as u64 {
                return Err(format!("there is no slide {n}, only {count}"));
            }
            self.choose_in_preview(n as usize - 1);
        }
        Ok(true)
    }

    fn tool_scripture(
        &mut self,
        input: &Value,
        progress: &mut Progress,
        cx: &mut Context<Self>,
    ) -> Step {
        let Some(reference) = input["reference"].as_str() else {
            return fail("reference is missing");
        };
        if !progress.started {
            if self.settings.current.no_scripture_tab {
                return fail(
                    "scripture is turned off in Options > Main Output > Scripture, \
                     \"Enable support for displaying scriptures\"",
                );
            }
            self.ensure_scripture_started();
            if let Some(failure) = &self.scripture.failure {
                return fail(failure.clone());
            }
            if self.scripture.catalog_pending || self.scripture.current.is_none() {
                return Step::Wait;
            }
            if let Some(wanted) = input["translation"].as_str() {
                let ids: Vec<&str> = self
                    .scripture
                    .translations
                    .iter()
                    .map(|entry| entry.info.id.as_str())
                    .collect();
                let found = ids.iter().find(|id| id.eq_ignore_ascii_case(wanted));
                let Some(id) = found.map(|id| (*id).to_owned()) else {
                    return fail(format!("installed translations: {}", ids.join(", ")));
                };
                self.choose_translation(id, cx);
            }
            progress.started = true;
            self.set_scripture_mode(resources::ScriptureMode::Reference, cx);
            let typed = self
                .scripture
                .input
                .update(cx, |input, cx| input.set_text(reference, cx).is_ok());
            if !typed {
                return fail("that reference is too long");
            }
            self.scripture_text_changed(cx);
        }
        if self.scripture.passage_loading() {
            return Step::Wait;
        }
        if let Some(note) = &self.scripture.note {
            return fail(note.text.clone());
        }
        if input["add_to_schedule"] == true {
            self.add_scripture_to_schedule();
        }
        Step::Settle
    }

    /// Preview has loaded and the newest cue and masks were acknowledged.
    pub(super) fn screen_settled(&self) -> bool {
        let waiting = self.waits_to_go_live()
            || !self.pending_cues.is_empty()
            || self.deferred_send.is_some()
            || self.preview.as_ref().is_some_and(|p| p.resolved.is_none())
            || self.schedule_busy();
        let output = self.output.as_ref().is_some_and(|output| {
            matches!(output.status(), Status::Starting)
                || output.wanted().or(output.in_flight()).is_some()
                || output.mask_pending().is_some()
        });
        !waiting && !output
    }

    pub(super) fn state_text(&self) -> String {
        let slides = |item: &Item| -> Vec<Value> {
            item.slides
                .iter()
                .enumerate()
                .map(|(i, slide)| {
                    let text: String = slide.text.chars().take(80).collect();
                    json!({ "slide": i + 1, "label": slide.label, "text": text })
                })
                .collect()
        };
        let on_air = self.live.as_ref().and_then(|live| live.entry);
        let items: Vec<Value> = self
            .schedule
            .entries()
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let mut item = json!({ "item": i + 1, "title": entry.name() });
                if !entry.note().is_empty() {
                    item["note"] = entry.note().into();
                }
                if entry.scripture.is_none() {
                    item["song_id"] = sela::assistant::library::hex(&entry.version.id.0).into();
                }
                if on_air == Some(entry.id) {
                    item["live"] = true.into();
                }
                if self.selected_entry == Some(entry.id) {
                    item["selected"] = true.into();
                }
                item
            })
            .collect();
        let recent: Vec<String> = self
            .recent_schedules()
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        let messages: Vec<&String> = [
            &self.live_message,
            &self.schedule_message,
            &self.library_error,
        ]
        .into_iter()
        .flatten()
        .collect();
        json!({
            "live_output": self.output_line(),
            "congregation_sees": self.on_screen(),
            "masks": { "black": self.masks.is_on(Mask::Black),
                       "clear": self.masks.is_on(Mask::Clear),
                       "logo": self.masks.is_on(Mask::Logo) },
            "live": self.live.as_ref().map(|item| json!({
                "title": item.title, "slide": self.live_slide.map(|i| i + 1),
                "slides": slides(item) })),
            "preview": self.preview.as_ref().map(|item| json!({
                "title": item.title, "slide": self.preview_slide + 1,
                "slides": slides(item) })),
            "schedule": { "file": self.schedule.path().map(|p| p.display().to_string()),
                          "unsaved_changes": self.schedule.is_dirty(), "items": items },
            "recent_schedules": recent,
            "messages": messages,
            "open_dialog": self.dialog.as_ref().map(|dialog| format!("{dialog:?}")),
        })
        .to_string()
    }

    fn commands_text(&self) -> String {
        let mut list: Vec<Value> = menus::commands(self)
            .into_iter()
            .map(|c| json!({ "id": c.id, "label": c.label, "available": c.enabled }))
            .collect();
        list.extend(commands().map(|c| json!({ "id": format!("{c:?}"), "button": true })));
        Value::from(list).to_string()
    }
}

/// Buttons `run_command` can press. The assistant's own is not among them,
/// nor are those of Profiles Manager…: a switch waits for its turn to end.
fn commands() -> impl Iterator<Item = Control> {
    Control::ALL.into_iter().filter(|c| {
        !matches!(
            c,
            Control::Assistant
                | Control::SongList
                | Control::ProfileAdd
                | Control::ProfileDelete
                | Control::ProfileNew
                | Control::ProfileSwitch
                | Control::ProfileEdit
        )
    })
}
