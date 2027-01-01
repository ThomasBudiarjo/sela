//! Keyboard navigation of Live and Preview (EW8-OBS-014, 048-052): arrows and
//! Home/End move slides, PageUp in the Live pane goes back one schedule
//! item, Go Live moves the Schedule on (EW8-OBS-082), label shortcuts jump to
//! a labelled slide. Slide steps stop at the ends of an item (EW8-OBS-051).
use super::*;
use super::{controls::Look, item_slides::Wanted};
use crate::ui::icons;
use sela::{labels::SCRIPTURE, settings::WindowView};

impl Operator {
    /// Home/End: first or last slide of the live item.
    pub(crate) fn live_edge(&mut self, last: bool) {
        let Some(count) = self.live.as_ref().map(|item| item.slides.len()) else {
            self.live_message = Some(t!(Msg::LiveNothingLive).into());
            return;
        };
        let target = if last { count.checked_sub(1) } else { Some(0) };
        let Some(target) = target.filter(|_| count > 0) else {
            return;
        };
        self.end_waiting_go_live();
        if self.requested_slide() != Some(target) {
            self.send_from_start(target);
        }
    }

    /// PageUp with the Live pane focused: the schedule item before the live
    /// one goes live at its first slide, and the Schedule moves on from there.
    /// Sela's rule: EasyWorship 8.0.49 did nothing (EW8-OBS-082).
    pub(crate) fn previous_live_item(&mut self) {
        if self.live.is_none() {
            self.live_message = Some(t!(Msg::LiveNothingLive).into());
            return;
        }
        let from = self
            .live_entry_on_load
            .or_else(|| {
                self.live
                    .as_ref()
                    .and_then(|item| item.entry)
                    .filter(|id| self.schedule.get(*id).is_some())
            })
            .or(self.selected_entry);
        let Some(id) = from.and_then(|from| self.schedule.neighbor(Some(from), false)) else {
            return;
        };
        self.select_entry(id);
        if self
            .preview
            .as_ref()
            .is_some_and(|item| item.entry == Some(id))
        {
            self.preview_slide = 0;
        }
        self.entry_to_live(id);
    }

    /// Preview shows this schedule entry, as the entry is now, and nothing that
    /// changes its look is on its way.
    pub(crate) fn entry_previewed(&self, id: EntryId) -> bool {
        let entry = self.schedule.get(id).zip(self.preview.as_ref());
        entry.is_some_and(|(entry, shown)| {
            (shown.version, shown.entry) == (entry.version, Some(id))
                && shown.chosen == entry.arrangement
                && self.shows_wanted_theme(shown)
        }) && !self.look_is_changing(id)
    }

    fn shows_wanted_theme(&self, shown: &Item) -> bool {
        shown.theme_view() == self.wanted_theme(shown)
    }

    /// The library song in Preview, when it is the selected one; whether it
    /// shows the theme it should.
    fn song_previewed(&self) -> Option<(Version, bool)> {
        let shown = self.preview.as_ref().filter(|item| {
            let library = item.entry.is_none() && self.selected_entry.is_none();
            library && !item.foreign && self.selected_song == Some(item.version)
        })?;
        Some((shown.version, self.shows_wanted_theme(shown)))
    }

    /// A Go Live waits for something that Preview shows by now without having
    /// loaded a song again: the change it waited for came to nothing.
    pub(crate) fn awaited_is_previewed(&self) -> bool {
        let entry = self.live_entry_on_load;
        entry.is_some_and(|id| self.selected_entry == entry && self.entry_previewed(id))
            || self
                .live_on_load
                .is_some_and(|version| self.song_previewed() == Some((version, true)))
    }

    /// Goes live with the selected entry, once it is in Preview.
    pub(crate) fn entry_to_live(&mut self, id: EntryId) {
        if self.entry_previewed(id) {
            self.live_entry_on_load = None;
            self.go_live_requested();
        } else if self.ready_for_cue() {
            self.end_waiting_go_live();
            self.live_entry_on_load = Some(id);
        }
    }

    /// Go Live before Preview shows the item that was just selected, or that the
    /// Schedule moved on to: that item is meant, not the one still shown. True
    /// when handled.
    pub(crate) fn go_live_advanced(&mut self) -> bool {
        let shown = self.preview.as_ref().and_then(|item| item.entry);
        let Some(id) = self.selected_entry.filter(|id| {
            let new = self.advanced == Some(*id) || shown != Some(*id);
            new && !self.entry_previewed(*id)
        }) else {
            return false;
        };
        // A further press while that one still loads means the item after it.
        let next = self
            .schedule
            .neighbor(Some(id), true)
            .filter(|_| self.live_entry_on_load == Some(id))
            // As when the Schedule moves on by itself (`advance_schedule`).
            .filter(|_| !self.settings.current.hold_schedule && self.selected_ids().len() < 2);
        if let Some(next) = next {
            self.select_entry(next);
            self.advanced = Some(next);
        }
        self.entry_to_live(next.unwrap_or(id));
        true
    }

    /// Go Live before Preview shows the library song that was just selected:
    /// that one is meant, not what is still shown. True when handled.
    pub(crate) fn go_live_selected(&mut self) -> bool {
        let song = self.selected_song.filter(|song| {
            // An item of the Schedule can be the same song.
            let shown = self.preview.as_ref();
            let shown = shown.filter(|item| item.entry.is_none() && !item.foreign);
            self.selected_entry.is_none() && shown.is_none_or(|item| item.version != *song)
        });
        if song.is_some() && self.ready_for_cue() {
            self.end_waiting_go_live();
            self.live_on_load = song;
        }
        song.is_some()
    }

    /// Go Live while Preview still shows the selected item with the song it had
    /// before Edit Item… or Update Items, or the song without the theme just
    /// tried on it: the audience gets what is wanted now, as soon as Preview
    /// has it. True when handled.
    pub(crate) fn go_live_replaced(&mut self) -> bool {
        if let Some((version, false)) = self.song_previewed() {
            if self.ready_for_cue() {
                self.end_waiting_go_live();
                self.live_on_load = Some(version);
            }
            return true;
        }
        let shown = self.preview.as_ref().and_then(|item| item.entry);
        let Some(id) = self
            .selected_entry
            .filter(|id| shown == Some(*id) && !self.entry_previewed(*id))
        else {
            return false;
        };
        self.entry_to_live(id);
        true
    }

    /// After a schedule item went live the Schedule selects the next one and
    /// Preview shows it; the last item stays selected (EW8-OBS-082). A
    /// selection of several items is left as it is (unobserved). Options ›
    /// Advanced turns this off for every way of going live (best guess: only
    /// the option's label and its on state were observed).
    pub(crate) fn advance_schedule(&mut self, from: EntryId) {
        // One pane shows both, and it must not leave the item that is live.
        if self.settings.current.hold_schedule || self.view() == WindowView::Combined {
            return;
        }
        // Its editor is about to open (`poll_item_edit`).
        let edited = self.item_edits.wanted == Some(from);
        if self.selected_entry != Some(from) || self.selected_ids().len() > 1 || edited {
            return;
        }
        if let Some(next) = self.schedule.neighbor(Some(from), true) {
            self.select_entry(next);
            self.advanced = Some(next);
        }
    }

    /// A completed label shortcut acts on Live only; an unknown label, or
    /// nothing live, changes nothing (EW8-OBS-052 best guess).
    pub(crate) fn jump_label(&mut self, key: char, number: Option<u32>) {
        let labels = &self.settings.current.labels;
        if !labels.rows().iter().any(|row| row.key == Some(key)) {
            return;
        }
        let Some(item) = &self.live else {
            self.live_message = Some(t!(Msg::LiveNothingLive).into());
            return;
        };
        let found = match &item.passage {
            // A number is that of a verse: the slide on which it begins. Of several
            // chapters with that verse, the one on the screen comes first.
            Some(passage) if labels.special(SCRIPTURE).key == Some(key) => match number {
                Some(number) => {
                    let on_screen = self.requested_slide().and_then(|at| item.verses.get(at));
                    let chapter = on_screen.map(|(first, _)| first.chapter);
                    let verses = passage.snapshot.verses.iter().map(|(id, _)| *id);
                    let verse = verses
                        .filter(|id| u32::from(id.verse) == number)
                        .min_by_key(|id| Some(id.chapter) != chapter);
                    verse.map(|id| item.slide_of(Some((id, 0))))
                }
                None => Some(0),
            },
            Some(_) => None,
            None => labels.find(&item.slides, key, number),
        };
        if let Some(index) = found {
            self.end_waiting_go_live();
            self.send(index);
        }
    }

    /// The newest command wins (EW8-OBS-066b): a Go Live still loading its song,
    /// or reading or checking its file, must not come after it.
    pub(crate) fn end_waiting_go_live(&mut self) {
        self.live_on_load = None;
        self.live_entry_on_load = None;
        self.media_items.stay_off_live();
        self.assets.drop_held();
    }

    /// A number and Enter: that slide of the live item, counted from one. A
    /// number it does not have changes nothing, like an unknown label.
    pub(crate) fn jump_slide(&mut self, number: usize) {
        let Some(item) = &self.live else {
            self.live_message = Some(t!(Msg::LiveNothingLive).into());
            return;
        };
        if let Some(index) = number.checked_sub(1).filter(|at| *at < item.slides.len()) {
            self.end_waiting_go_live();
            if self.requested_slide() == Some(index) {
                self.send(index);
            } else {
                self.send_from_start(index);
            }
        }
    }

    /// Before another item goes live: a presentation keeps its place, so Go
    /// Back returns to it (EW8-OBS-112). Another presentation ends that; one
    /// picture or video is none.
    pub(crate) fn keep_place(&mut self, next: &Item) {
        let has_place = |item: &Item| item.is_presentation() && item.slides.len() > 1;
        // The same item, which has one slide by now, is no place to go back to.
        let same = |item: &Item| item.entry.is_some() && item.entry == next.entry;
        let back = self.go_back.as_ref().map(|(item, _)| item);
        if has_place(next) || back.is_some_and(same) {
            self.go_back = None;
            return;
        }
        let left = self.live.as_ref().zip(self.requested_slide());
        if let Some((item, slide)) = left.filter(|(item, _)| has_place(item) && !same(item)) {
            self.go_back = Some((item.clone(), slide));
        }
    }

    /// The presentation that was live before, at the slide it was left at. Its
    /// files are checked again, as for Go Live.
    pub(crate) fn go_back_requested(&mut self) {
        let Some((item, slide)) = self.go_back.clone() else {
            return;
        };
        self.unmask.cancel();
        self.end_waiting_go_live();
        let combined = self.view() == WindowView::Combined;
        let listed = item.entry.and_then(|id| self.schedule.get(id));
        // The combined pane shows what is live, and slides that were edited in the
        // Schedule meanwhile are not shown as they were.
        if let Some(entry) = listed.filter(|entry| {
            combined || (entry.version, entry.arrangement) != (item.version, item.chosen)
        }) {
            let id = entry.id;
            if let Some(slide) = Wanted::of(&item, slide) {
                self.choose_slide(id, slide, true);
            }
            return;
        }
        if !self.ready_for_cue() {
            return;
        }
        if combined {
            self.selected_song = None;
            self.clear_entry_selection();
            self.preview = Some(item.clone());
            self.preview_slide = slide;
        }
        if !self.hold_go_live_for_check(&item, slide, false) {
            self.go_live_item(item, slide, false);
        }
    }

    /// The button for it at the top of Live.
    pub(crate) fn go_back_button(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (item, slide) = self.go_back.as_ref()?;
        let label = t!(
            Msg::GoBackTo,
            title = item.title,
            index = slide + 1,
            count = item.slides.len()
        );
        let icon = Some(icons::CHEVRON_LEFT);
        let button = self.look_button(
            Control::GoBack,
            "live-go-back",
            label,
            Look::Secondary,
            icon,
            cx,
        );
        // A long title is cut off, not the slide.
        let button = button.min_w_0().justify_start().overflow_hidden();
        Some(super::schedule::pane_tool(button).into_any_element())
    }

    /// Up/Down with a Preview slide focused move the selection only
    /// (EW8-OBS-049); returns the slide now selected.
    pub(crate) fn step_preview(&mut self, forward: bool) -> Option<usize> {
        let count = self.preview.as_ref()?.slides.len();
        let target = if forward {
            self.preview_slide + 1
        } else {
            self.preview_slide.checked_sub(1)?
        };
        (target < count).then(|| {
            self.choose_in_preview(target);
            target
        })
    }

    /// Home/End with a Preview slide focused: the first or last slide of the
    /// previewed item; Live does not move (EW8-OBS-049). Returns that slide.
    pub(crate) fn preview_edge(&mut self, last: bool) -> Option<usize> {
        let end = self.preview.as_ref()?.slides.len().checked_sub(1)?;
        self.choose_in_preview(if last { end } else { 0 });
        Some(self.preview_slide)
    }

    /// Home/End with the Schedule focused select the first or last item.
    pub(crate) fn select_schedule_edge(&mut self, last: bool) {
        let entries = self.schedule.entries();
        let id = if last {
            entries.last()
        } else {
            entries.first()
        }
        .map(|entry| entry.id);
        if let Some(id) = id {
            self.select_entry(id);
        }
    }
}
