//! Operator schedule: an ordered list of entries, each pinning one immutable
//! song revision. Entry IDs are session-local identities for selection and
//! Live. They are not persisted, so reopening a schedule allocates fresh IDs
//! that never match an entry from an earlier schedule in the same session.
//! The schedule's document is a `.selaschedule` file (see `schedule_file`).
use crate::arrangement::VariantId;
use crate::background::Background;
use crate::scripture::{Snapshot, VerseId};
use crate::storage::{MAX_ITEMS, Version};
use crate::theme::Theme;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EntryId(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub version: Version,
    pub title: String,
    /// The arrangement this occurrence plays; None is the song's first. It
    /// belongs to the entry, never to the library song, so a duplicate can
    /// differ from its original.
    pub arrangement: Option<VariantId>,
    /// The entry's theme snapshot (M1-08). `None` until the entry is first
    /// shown or saved, when the song's library theme is captured; later
    /// library theme edits never reach it until a theme is applied again.
    pub theme: Option<ItemTheme>,
    /// A scripture item's pinned verses (M4-04); `None` for a song. Its
    /// `version` is `Snapshot::version`, which no library song has.
    pub scripture: Option<Arc<Snapshot>>,
    /// What the operator wrote about this item (M1-09a).
    pub remarks: Option<Remarks>,
}

impl Entry {
    /// The operator's own title for the item, else its song's or reference.
    pub fn name(&self) -> &str {
        match self.remarks.as_ref().map(Remarks::title) {
            Some(title) if !title.is_empty() => title,
            _ => &self.title,
        }
    }

    pub fn note(&self) -> &str {
        self.remarks.as_ref().map_or("", Remarks::note)
    }
}

/// Longest title or note the operator can give an item.
pub const MAX_REMARK_BYTES: usize = 1024;

/// A title and a note of the operator's own for one item of the Schedule.
/// The audience sees neither.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remarks {
    title: String,
    note: String,
    /// Tells two apart in a `Pin`.
    stamp: u64,
}

impl Remarks {
    /// `None` when there is nothing to remember. Line breaks and other control
    /// characters become spaces; a text that is too long is cut.
    pub fn new(title: &str, note: &str) -> Option<Self> {
        let clean = |text: &str| {
            let text = text.replace(char::is_control, " ");
            let text = text.trim();
            text[..text.floor_char_boundary(MAX_REMARK_BYTES)].to_owned()
        };
        let (title, note) = (clean(title), clean(note));
        if title.is_empty() && note.is_empty() {
            return None;
        }
        let mut hash = Sha256::new();
        hash.update((title.len() as u64).to_le_bytes());
        hash.update(&title);
        hash.update(&note);
        let stamp = u64::from_le_bytes(hash.finalize()[..8].try_into().unwrap());
        Some(Self { title, note, stamp })
    }

    /// Empty: the item keeps the title of its song.
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    pub fn stamp(&self) -> u64 {
        self.stamp
    }
}

/// A slide of Bible verses: the verse it begins with, and how many slides before
/// it begin with the same one, since a long verse goes on over several.
pub type VersePart = (VerseId, u16);

/// A schedule entry's own copy of the theme it renders with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemTheme {
    pub theme: Theme,
    /// Applied to the item by the operator; otherwise captured from the
    /// song's library theme. Only explicit themes make the schedule dirty.
    pub explicit: bool,
    /// Slides of Bible verses that look otherwise (M1-08c), in order. A song has
    /// the looks of its slides itself.
    pub verses: Vec<(VersePart, Theme)>,
}

impl ItemTheme {
    pub fn new(theme: Theme, explicit: bool) -> Self {
        Self {
            theme,
            explicit,
            verses: Vec::new(),
        }
    }

    /// Every theme in it.
    pub fn themes(&self) -> impl Iterator<Item = &Theme> {
        std::iter::once(&self.theme).chain(self.verses.iter().map(|(_, theme)| theme))
    }

    pub fn themes_mut(&mut self) -> impl Iterator<Item = &mut Theme> {
        std::iter::once(&mut self.theme).chain(self.verses.iter_mut().map(|(_, theme)| theme))
    }

    /// What this slide looks like.
    pub fn of(&self, verse: VersePart) -> &Theme {
        let own = self.verses.iter().find(|(at, _)| *at == verse);
        own.map_or(&self.theme, |(_, theme)| theme)
    }

    /// `theme` for this slide.
    pub fn with_verse(&self, verse: VersePart, theme: Theme) -> Self {
        let mut look = self.clone();
        look.verses.retain(|(at, _)| *at != verse);
        look.verses.push((verse, theme));
        look.verses.sort_by_key(|(at, _)| *at);
        look
    }

    /// `background` behind that slide, or behind all of them, also those that
    /// had one of their own.
    pub fn with_background(&self, verse: Option<VersePart>, background: &Background) -> Self {
        if let Some(verse) = verse {
            let mut theme = self.of(verse).clone();
            theme.background = Some(background.clone());
            return self.with_verse(verse, theme);
        }
        let mut look = self.clone();
        look.explicit = true;
        for theme in look.themes_mut() {
            theme.background = Some(background.clone());
        }
        look
    }

    fn hashed(&self, of: fn(&Theme) -> u64) -> u64 {
        if self.verses.is_empty() {
            return of(&self.theme);
        }
        let mut hash = Sha256::new();
        hash.update(of(&self.theme).to_le_bytes());
        for ((verse, part), theme) in &self.verses {
            hash.update(verse.key().to_le_bytes());
            hash.update(part.to_le_bytes());
            hash.update(of(theme).to_le_bytes());
        }
        u64::from_le_bytes(hash.finalize()[..8].try_into().unwrap())
    }

    /// Identity of the rendered look, as `Theme::key`.
    pub fn key(&self) -> u64 {
        self.hashed(Theme::key)
    }

    /// Identity of the whole value, as `Theme::stamp`.
    pub fn stamp(&self) -> u64 {
        self.hashed(Theme::stamp)
    }

    /// Whether the operator chose any of it.
    pub fn is_chosen(&self) -> bool {
        self.explicit || !self.verses.is_empty()
    }

    /// `stamp` of what the operator chose; `None` when that is nothing.
    pub fn chosen(&self) -> Option<u64> {
        self.is_chosen().then(|| self.stamp())
    }
}

/// One item as a schedule file or an autosaved revision holds it. The fields
/// are those of `Entry`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredItem {
    pub pin: Pin,
    pub title: String,
    pub theme: Option<ItemTheme>,
    pub scripture: Option<Arc<Snapshot>>,
    pub remarks: Option<Remarks>,
}

impl StoredItem {
    /// A scripture item's version is that of its verses.
    fn valid(&self) -> bool {
        self.scripture
            .as_ref()
            .is_none_or(|s| s.valid() && s.version() == self.pin.version)
    }
}

/// What a saved schedule remembers about one entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pin {
    pub version: Version,
    pub arrangement: Option<VariantId>,
    /// `ItemTheme::chosen`: of a look the operator chose.
    pub theme: Option<u64>,
    /// Of the operator's own title and note.
    pub remarks: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// `storage::MAX_ITEMS` entries already.
    Full,
    /// A stored schedule and its resolved songs disagree.
    Invalid,
}

#[derive(Debug, Default)]
pub struct Schedule {
    entries: Vec<Entry>,
    next: u64,
    path: Option<PathBuf>,
    /// Revisions as last saved or opened; differs from `entries` when dirty.
    baseline: Vec<Pin>,
    /// Bumped whenever the document is replaced (open, clear), so a save
    /// that finishes late can tell it no longer describes the current one.
    document: u64,
}

impl Schedule {
    pub fn document(&self) -> u64 {
        self.document
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The schedule file; `None` while untitled.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// File name shown for the schedule; `None` while untitled.
    pub fn name(&self) -> Option<String> {
        self.path.as_deref().map(crate::schedule_file::display_name)
    }

    pub fn is_dirty(&self) -> bool {
        self.pins().ne(self.baseline.iter().copied())
    }

    pub fn index(&self, id: EntryId) -> Option<usize> {
        self.entries.iter().position(|e| e.id == id)
    }

    pub fn get(&self, id: EntryId) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn allocate(&mut self) -> EntryId {
        self.next += 1;
        EntryId(self.next)
    }

    /// Inserts before the entry at `at`, or appends when `at` is past the end.
    /// The same revision may appear more than once; each gets its own entry.
    pub fn insert(&mut self, at: usize, version: Version, title: String) -> Result<EntryId, Error> {
        if self.entries.len() >= MAX_ITEMS {
            return Err(Error::Full);
        }
        let id = self.allocate();
        let at = at.min(self.entries.len());
        self.entries.insert(
            at,
            Entry {
                id,
                version,
                title,
                arrangement: None,
                theme: None,
                scripture: None,
                remarks: None,
            },
        );
        Ok(id)
    }

    /// Inserts a scripture item pinning `snapshot`, titled with its
    /// reference, before the entry at `at` (past the end appends).
    pub fn insert_scripture(
        &mut self,
        at: usize,
        snapshot: Snapshot,
        title: String,
    ) -> Result<EntryId, Error> {
        if !snapshot.valid() {
            return Err(Error::Invalid);
        }
        if self.entries.len() >= MAX_ITEMS {
            return Err(Error::Full);
        }
        let id = self.allocate();
        let at = at.min(self.entries.len());
        self.entries.insert(
            at,
            Entry {
                id,
                version: snapshot.version(),
                title,
                arrangement: None,
                theme: None,
                scripture: Some(Arc::new(snapshot)),
                remarks: None,
            },
        );
        Ok(id)
    }

    pub fn push(&mut self, version: Version, title: String) -> Result<EntryId, Error> {
        self.insert(usize::MAX, version, title)
    }

    pub fn remove(&mut self, id: EntryId) -> Option<Entry> {
        let index = self.index(id)?;
        Some(self.entries.remove(index))
    }

    /// Moves the entry so it ends up at `index` (clamped). Returns whether the
    /// order changed.
    pub fn move_to(&mut self, id: EntryId, index: usize) -> bool {
        let Some(from) = self.index(id) else {
            return false;
        };
        let to = index.min(self.entries.len() - 1);
        if from == to {
            return false;
        }
        let entry = self.entries.remove(from);
        self.entries.insert(to, entry);
        true
    }

    /// Inserts a copy of each entry in `ids` directly after its original, with
    /// a fresh ID. Nothing is copied when the copies would not fit. Returns
    /// the new IDs in schedule order.
    pub fn duplicate(&mut self, ids: &[EntryId]) -> Result<Vec<EntryId>, Error> {
        let originals: Vec<EntryId> = self
            .entries
            .iter()
            .map(|e| e.id)
            .filter(|id| ids.contains(id))
            .collect();
        if self.entries.len() + originals.len() > MAX_ITEMS {
            return Err(Error::Full);
        }
        let mut copies = Vec::with_capacity(originals.len());
        for original in originals {
            let id = self.allocate();
            let at = self.index(original).map_or(self.entries.len(), |i| i + 1);
            let mut entry = self.entries[at - 1].clone();
            entry.id = id;
            self.entries.insert(at, entry);
            copies.push(id);
        }
        Ok(copies)
    }

    /// Inserts copies of `entries` before the entry at `at` (past the end
    /// appends), each with a fresh ID. Nothing is inserted when they would not
    /// all fit. Returns the new IDs in order.
    pub fn paste(&mut self, at: usize, entries: &[Entry]) -> Result<Vec<EntryId>, Error> {
        if self.entries.len() + entries.len() > MAX_ITEMS {
            return Err(Error::Full);
        }
        let at = at.min(self.entries.len());
        let copies: Vec<Entry> = entries
            .iter()
            .map(|entry| Entry {
                id: self.allocate(),
                ..entry.clone()
            })
            .collect();
        let ids = copies.iter().map(|entry| entry.id).collect();
        self.entries.splice(at..at, copies);
        Ok(ids)
    }

    /// Moves every entry in `ids` so the group sits just before the entry
    /// that is at `before` now (`usize::MAX` or past the end: the end). The
    /// group keeps its relative order. Returns whether the order changed.
    pub fn move_group(&mut self, ids: &[EntryId], before: usize) -> bool {
        let before = before.min(self.entries.len());
        let selected = |e: &Entry| ids.contains(&e.id);
        let landing = self.entries[..before]
            .iter()
            .filter(|e| !selected(e))
            .count();
        let (group, mut rest): (Vec<Entry>, Vec<Entry>) =
            self.entries.iter().cloned().partition(selected);
        if group.is_empty() {
            return false;
        }
        let tail = rest.split_off(landing);
        let moved = rest
            .into_iter()
            .chain(group)
            .chain(tail)
            .collect::<Vec<_>>();
        let changed = moved
            .iter()
            .map(|e| e.id)
            .ne(self.entries.iter().map(|e| e.id));
        self.entries = moved;
        changed
    }

    /// Moves the group one step up or down as a block; entries already at
    /// that edge, or blocked by a neighbour that is also moving, stay put.
    pub fn move_group_by(&mut self, ids: &[EntryId], up: bool) -> bool {
        let mut changed = false;
        let len = self.entries.len();
        let order: Vec<usize> = if up {
            (0..len).collect()
        } else {
            (0..len).rev().collect()
        };
        for index in order {
            if !ids.contains(&self.entries[index].id) {
                continue;
            }
            let neighbour = if up {
                index.checked_sub(1)
            } else {
                (index + 1 < len).then_some(index + 1)
            };
            if let Some(other) = neighbour
                && !ids.contains(&self.entries[other].id)
            {
                self.entries.swap(index, other);
                changed = true;
            }
        }
        changed
    }

    /// Re-pins an entry to another revision of its song.
    pub fn set_version(&mut self, id: EntryId, version: Version, title: String) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(entry) => {
                entry.version = version;
                entry.title = title;
                true
            }
            None => false,
        }
    }

    /// Other words for one entry's Bible verses. False when it is gone.
    pub fn set_scripture(&mut self, id: EntryId, verses: Arc<Snapshot>, title: String) -> bool {
        if !verses.valid() || !self.set_version(id, verses.version(), title) {
            return false;
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.scripture = Some(verses);
        }
        true
    }

    /// Gives one entry a title and a note of its own, or takes them away.
    pub fn set_remarks(&mut self, id: EntryId, remarks: Option<Remarks>) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.remarks = remarks;
        }
    }

    /// Chooses the arrangement for one entry only. False for an unknown entry.
    pub fn set_arrangement(&mut self, id: EntryId, arrangement: Option<VariantId>) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(entry) => {
                entry.arrangement = arrangement;
                true
            }
            None => false,
        }
    }

    /// Applies `theme` to every entry in `ids` as an explicit snapshot, or
    /// with `None` drops their snapshots so each captures its song's library
    /// theme again when next shown. Returns how many entries changed.
    pub fn set_theme(&mut self, ids: &[EntryId], theme: Option<&Theme>) -> usize {
        let wanted = theme.map(|theme| ItemTheme::new(theme.clone(), true));
        let mut changed = 0;
        for entry in self.entries.iter_mut().filter(|e| ids.contains(&e.id)) {
            if entry.theme != wanted {
                entry.theme = wanted.clone();
                changed += 1;
            }
        }
        changed
    }

    /// Records `theme` as the entry's captured snapshot unless it already
    /// has one. Returns the snapshot the entry renders with.
    pub fn capture_theme(&mut self, id: EntryId, theme: &Theme) -> Option<&ItemTheme> {
        let entry = self.entries.iter_mut().find(|e| e.id == id)?;
        let captured = || ItemTheme::new(theme.clone(), false);
        Some(entry.theme.get_or_insert_with(captured))
    }

    /// The look of one item, also of single slides of its verses.
    pub fn set_look(&mut self, id: EntryId, look: ItemTheme) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) {
            entry.theme = Some(look);
        }
    }

    /// One step towards the start (`up`) or the end. False at the boundary.
    pub fn move_by(&mut self, id: EntryId, up: bool) -> bool {
        match self.index(id) {
            Some(0) if up => false,
            Some(index) if up => self.move_to(id, index - 1),
            Some(index) => self.move_to(id, index + 1),
            None => false,
        }
    }

    /// The next (`forward`) or previous entry. Without a current entry, or
    /// when it was removed, starts at the first (forward) or last entry.
    /// `None` at either end: navigation stops rather than wrapping.
    pub fn neighbor(&self, from: Option<EntryId>, forward: bool) -> Option<EntryId> {
        let target = match from.and_then(|id| self.index(id)) {
            Some(index) if forward => index + 1,
            Some(index) => index.checked_sub(1)?,
            None if forward => 0,
            None => self.entries.len().checked_sub(1)?,
        };
        self.entries.get(target).map(|e| e.id)
    }

    /// The pinned revisions in order: what a save writes.
    pub fn versions(&self) -> Vec<Version> {
        self.entries.iter().map(|e| e.version).collect()
    }

    /// Entries as a save writes them: revision plus chosen arrangement.
    pub fn pins(&self) -> impl Iterator<Item = Pin> + '_ {
        self.entries.iter().map(|e| Pin {
            version: e.version,
            arrangement: e.arrangement,
            theme: e.theme.as_ref().and_then(ItemTheme::chosen),
            remarks: e.remarks.as_ref().map(Remarks::stamp),
        })
    }

    /// Records a completed save of `pins` to `path`. Edits made while the
    /// save was in flight stay dirty.
    pub fn mark_saved(&mut self, path: PathBuf, pins: Vec<Pin>) {
        self.path = Some(path);
        self.baseline = pins;
    }

    fn hold(&mut self, items: Vec<StoredItem>) {
        self.document += 1;
        self.entries = self.entries_of(items);
    }

    /// With IDs of this Schedule.
    fn entries_of(&mut self, items: Vec<StoredItem>) -> Vec<Entry> {
        items
            .into_iter()
            .map(|item| Entry {
                id: self.allocate(),
                version: item.pin.version,
                title: item.title,
                arrangement: item.pin.arrangement,
                theme: item.theme,
                scripture: item.scripture,
                remarks: item.remarks,
            })
            .collect()
    }

    /// Replaces the contents with a schedule file's items, in file order. The
    /// stamps in a pin are derived from the item.
    pub fn open(&mut self, path: PathBuf, items: Vec<StoredItem>) -> Result<(), Error> {
        if items.len() > MAX_ITEMS || !items.iter().all(StoredItem::valid) {
            return Err(Error::Invalid);
        }
        self.hold(items);
        self.baseline = self.pins().collect();
        self.path = Some(path);
        Ok(())
    }

    /// The items of another schedule file after these. Its file and what was
    /// saved stay.
    pub fn append(&mut self, items: Vec<StoredItem>) -> Result<Vec<EntryId>, Error> {
        if !items.iter().all(StoredItem::valid) {
            return Err(Error::Invalid);
        }
        if self.entries.len() + items.len() > MAX_ITEMS {
            return Err(Error::Full);
        }
        let added = self.entries_of(items);
        let ids = added.iter().map(|entry| entry.id).collect();
        self.entries.extend(added);
        Ok(ids)
    }

    /// An empty, untitled schedule. Entry IDs keep counting.
    pub fn clear(&mut self) {
        self.document += 1;
        self.entries.clear();
        self.path = None;
        self.baseline.clear();
    }

    /// Pins as last saved or opened (empty while untitled).
    pub fn baseline(&self) -> &[Pin] {
        &self.baseline
    }

    /// Replaces the contents with an autosaved revision (M1-12): its entries,
    /// its file and that file's baseline, so edits that were not saved to
    /// the file stay unsaved. Fresh entry IDs, like `open`.
    pub fn restore(
        &mut self,
        path: Option<PathBuf>,
        items: Vec<StoredItem>,
        baseline: Vec<Pin>,
    ) -> Result<(), Error> {
        if items.len() > MAX_ITEMS
            || baseline.len() > MAX_ITEMS
            || !items.iter().all(StoredItem::valid)
        {
            return Err(Error::Invalid);
        }
        self.hold(items);
        self.baseline = baseline;
        self.path = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Id;

    fn v(n: u8, revision: i64) -> Version {
        Version {
            id: Id([n; 16]),
            revision,
        }
    }

    fn pin(n: u8, revision: i64) -> Pin {
        Pin {
            version: v(n, revision),
            arrangement: None,
            theme: None,
            remarks: None,
        }
    }

    fn stored(pin: Pin, title: &str) -> StoredItem {
        StoredItem {
            pin,
            title: title.into(),
            theme: None,
            scripture: None,
            remarks: None,
        }
    }

    fn order(s: &Schedule) -> Vec<EntryId> {
        s.entries().iter().map(|e| e.id).collect()
    }

    #[test]
    fn duplicates_are_separate_entries() {
        let mut s = Schedule::default();
        let a = s.push(v(1, 1), "A".into()).unwrap();
        let b = s.push(v(1, 1), "A".into()).unwrap();
        assert_ne!(a, b);
        assert_eq!(s.entries().len(), 2);
        assert_eq!(s.remove(b).unwrap().id, b);
        assert_eq!(order(&s), [a]);
        assert!(s.remove(b).is_none());
    }

    #[test]
    fn insert_clamps_and_limit_is_enforced() {
        let mut s = Schedule::default();
        let a = s.push(v(1, 1), "A".into()).unwrap();
        let b = s.insert(0, v(2, 1), "B".into()).unwrap();
        let c = s.insert(99, v(3, 1), "C".into()).unwrap();
        assert_eq!(order(&s), [b, a, c]);
        while s.entries().len() < MAX_ITEMS {
            s.push(v(4, 1), "D".into()).unwrap();
        }
        assert_eq!(s.push(v(5, 1), "E".into()), Err(Error::Full));
        assert_eq!(s.entries().len(), MAX_ITEMS);
    }

    #[test]
    fn reorder_keeps_identity() {
        let mut s = Schedule::default();
        let ids: Vec<_> = (1..=4)
            .map(|n| s.push(v(n, 1), n.to_string()).unwrap())
            .collect();
        assert!(s.move_to(ids[0], 2));
        assert_eq!(order(&s), [ids[1], ids[2], ids[0], ids[3]]);
        assert!(s.move_to(ids[3], 0));
        assert_eq!(order(&s), [ids[3], ids[1], ids[2], ids[0]]);
        assert!(!s.move_to(ids[0], 99), "already last");
        assert!(!s.move_by(ids[3], true), "already first");
        assert!(s.move_by(ids[3], false));
        assert_eq!(order(&s), [ids[1], ids[3], ids[2], ids[0]]);
        assert!(s.move_by(ids[0], true));
        assert_eq!(order(&s), [ids[1], ids[3], ids[0], ids[2]]);
        let removed = s.remove(ids[1]).unwrap().id;
        assert!(!s.move_to(removed, 0));
        assert_eq!(s.get(ids[0]).unwrap().version, v(1, 1));
    }

    fn six() -> (Schedule, Vec<EntryId>) {
        let mut s = Schedule::default();
        let ids = (1..=6)
            .map(|n| s.push(v(n, 1), n.to_string()).unwrap())
            .collect();
        (s, ids)
    }

    #[test]
    fn group_moves_to_the_end_keeping_relative_order() {
        let (mut s, ids) = six();
        assert!(s.move_group(&[ids[3], ids[1]], usize::MAX));
        assert_eq!(
            order(&s),
            [ids[0], ids[2], ids[4], ids[5], ids[1], ids[3]],
            "1,3,5,6,2,4"
        );
        assert!(!s.move_group(&[ids[1], ids[3]], usize::MAX), "already last");
    }

    #[test]
    fn group_drops_before_a_row_and_same_place_is_a_no_op() {
        let (mut s, ids) = six();
        assert!(s.move_group(&[ids[4], ids[5]], 1));
        assert_eq!(order(&s), [ids[0], ids[4], ids[5], ids[1], ids[2], ids[3]]);
        let (mut s, ids) = six();
        assert!(!s.move_group(&[ids[2]], 2), "before itself");
        assert!(!s.move_group(&[ids[2]], 3), "before its successor");
        assert!(s.move_group(&[ids[0]], 3));
        assert_eq!(order(&s)[..3], [ids[1], ids[2], ids[0]]);
        assert!(!s.move_group(&[], 0));
    }

    #[test]
    fn group_steps_as_a_block_and_stops_at_the_edge() {
        let (mut s, ids) = six();
        assert!(s.move_group_by(&[ids[1], ids[2], ids[4]], true));
        assert_eq!(order(&s), [ids[1], ids[2], ids[0], ids[4], ids[3], ids[5]]);
        assert!(!s.move_group_by(&[ids[1], ids[2]], true), "at the top");
        let (mut s, ids) = six();
        assert!(!s.move_group_by(&[ids[4], ids[5]], false), "at the bottom");
        assert!(s.move_group_by(&[ids[1], ids[4]], false));
        assert_eq!(order(&s), [ids[0], ids[2], ids[1], ids[3], ids[5], ids[4]]);
    }

    #[test]
    fn duplicate_is_independent_and_follows_its_original() {
        let (mut s, ids) = six();
        let copies = s.duplicate(&[ids[1]]).unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(order(&s)[1..3], [ids[1], copies[0]]);
        assert_eq!(s.get(copies[0]).unwrap().title, "2");
        assert_eq!(s.get(copies[0]).unwrap().version, v(2, 1));
        assert!(s.set_version(copies[0], v(2, 2), "2b".into()));
        assert_eq!(
            s.get(ids[1]).unwrap().version,
            v(2, 1),
            "original unchanged"
        );
        s.remove(ids[1]);
        assert!(s.get(copies[0]).is_some(), "copy survives its original");
    }

    #[test]
    fn arrangement_belongs_to_the_entry_and_is_part_of_the_saved_state() {
        let (mut s, ids) = six();
        let (full, short) = (VariantId(Id([7; 16])), VariantId(Id([8; 16])));
        assert!(s.set_arrangement(ids[1], Some(full)));
        let copies = s.duplicate(&[ids[1]]).unwrap();
        assert_eq!(
            s.get(copies[0]).unwrap().arrangement,
            Some(full),
            "copy starts equal"
        );
        assert!(s.set_arrangement(copies[0], Some(short)));
        assert_eq!(s.get(ids[1]).unwrap().arrangement, Some(full));
        assert_eq!(s.get(copies[0]).unwrap().arrangement, Some(short));
        assert!(!s.set_arrangement(EntryId(999), None));
        let saved: Vec<Pin> = s.pins().collect();
        s.mark_saved(PathBuf::from("C:/x/A.selaschedule"), saved);
        assert!(!s.is_dirty());
        s.set_arrangement(copies[0], Some(full));
        assert!(
            s.is_dirty(),
            "changing only the arrangement is an unsaved change"
        );
        s.set_arrangement(copies[0], Some(short));
        assert!(!s.is_dirty());
    }

    #[test]
    fn duplicate_is_all_or_nothing_at_the_limit() {
        let mut s = Schedule::default();
        let ids: Vec<_> = (0..MAX_ITEMS - 1)
            .map(|n| s.push(v(1, n as i64), "x".into()).unwrap())
            .collect();
        assert_eq!(s.duplicate(&[ids[0], ids[1]]), Err(Error::Full));
        assert_eq!(s.entries().len(), MAX_ITEMS - 1);
        assert_eq!(s.duplicate(&[ids[0]]).unwrap().len(), 1);
    }

    #[test]
    fn neighbor_stops_at_the_ends() {
        let mut s = Schedule::default();
        assert_eq!(s.neighbor(None, true), None);
        assert_eq!(s.neighbor(None, false), None);
        let a = s.push(v(1, 1), "A".into()).unwrap();
        let b = s.push(v(2, 1), "B".into()).unwrap();
        assert_eq!(s.neighbor(None, true), Some(a));
        assert_eq!(s.neighbor(None, false), Some(b));
        assert_eq!(s.neighbor(Some(a), true), Some(b));
        assert_eq!(s.neighbor(Some(b), true), None);
        assert_eq!(s.neighbor(Some(a), false), None);
        assert_eq!(s.neighbor(Some(b), false), Some(a));
        s.remove(a);
        assert_eq!(s.neighbor(Some(a), true), Some(b), "removed restarts");
    }

    #[test]
    fn dirty_tracks_saved_revisions() {
        let mut s = Schedule::default();
        assert!(!s.is_dirty());
        let a = s.push(v(1, 1), "A".into()).unwrap();
        let b = s.push(v(2, 1), "B".into()).unwrap();
        assert!(s.is_dirty());
        let snapshot: Vec<Pin> = s.pins().collect();
        s.push(v(3, 1), "C".into()).unwrap();
        s.mark_saved(PathBuf::from("C:/x/Sunday.selaschedule"), snapshot);
        assert!(s.is_dirty(), "edit during the save stays unsaved");
        let c = s.neighbor(Some(b), true).unwrap();
        s.remove(c);
        assert!(!s.is_dirty());
        assert_eq!(s.name().as_deref(), Some("Sunday.selaschedule"));
        s.move_to(a, 1);
        assert!(s.is_dirty());
        s.move_to(a, 0);
        assert!(!s.is_dirty(), "restored order is clean");
    }

    #[test]
    fn the_document_generation_changes_on_open_and_clear_only() {
        let mut s = Schedule::default();
        let first = s.document();
        s.push(v(1, 1), "A".into()).unwrap();
        s.mark_saved("a".into(), s.pins().collect());
        assert_eq!(s.document(), first);
        s.open("b".into(), vec![stored(pin(2, 1), "B")]).unwrap();
        let opened = s.document();
        assert_ne!(opened, first);
        s.clear();
        assert_ne!(s.document(), opened);
    }

    fn snapshot(text: &str) -> Snapshot {
        use crate::scripture::{Book, TranslationInfo, VerseId};
        let info = TranslationInfo {
            id: "SYN".into(),
            name: "Synthetic".into(),
            language: "en".into(),
            rights: String::new(),
            source: String::new(),
            redistributable: true,
            bundled: false,
        };
        let id = VerseId::new(Book::from_number(43).unwrap(), 3, 16).unwrap();
        Snapshot::new(&info, &[(id, text.into())])
    }

    #[test]
    fn scripture_items_pin_their_snapshot_and_reopen_with_it() {
        let mut s = Schedule::default();
        let song = s.push(v(1, 1), "Song".into()).unwrap();
        let verse = s
            .insert_scripture(0, snapshot("One"), "John 3:16 (SYN)".into())
            .unwrap();
        assert_eq!(order(&s), [verse, song]);
        let entry = s.get(verse).unwrap().clone();
        assert_eq!(entry.version, snapshot("One").version());
        assert_eq!(entry.scripture.as_deref(), Some(&snapshot("One")));
        assert!(s.get(song).unwrap().scripture.is_none());
        let copies = s.duplicate(&[verse]).unwrap();
        assert_eq!(s.get(copies[0]).unwrap().scripture, entry.scripture.clone());
        let mut bad = snapshot("One");
        bad.verses.clear();
        assert_eq!(s.insert_scripture(0, bad, "x".into()), Err(Error::Invalid));
        // It takes a theme as a song does.
        let navy = crate::theme::tests::styled();
        assert_eq!(s.set_theme(&[verse, song], Some(&navy)), 2);
        assert_eq!(s.get(verse).unwrap().theme.as_ref().unwrap().theme, navy);
        assert_eq!(s.set_theme(&[verse, song], None), 2);

        let pins: Vec<Pin> = s.pins().collect();
        s.mark_saved("a.selaschedule".into(), pins.clone());
        assert!(!s.is_dirty());
        let verses = |text| StoredItem {
            scripture: Some(Arc::new(snapshot(text))),
            ..stored(pins[0], "John 3:16 (SYN)")
        };
        let items = vec![verses("One"), stored(pins[2], "Song")];
        s.open("b.selaschedule".into(), items).unwrap();
        assert_eq!(s.entries().len(), 2);
        assert_eq!(s.entries()[0].scripture.as_deref(), Some(&snapshot("One")));
        // A snapshot whose content does not match its pin is refused.
        assert_eq!(
            s.open("c.selaschedule".into(), vec![verses("Other")]),
            Err(Error::Invalid)
        );
        assert_eq!(s.entries().len(), 2, "a refused open keeps contents");
    }

    #[test]
    fn open_allocates_fresh_ids_and_validates() {
        let mut s = Schedule::default();
        let old = s.push(v(1, 1), "A".into()).unwrap();
        let too_many = (0..=MAX_ITEMS)
            .map(|n| stored(pin(1, 1), &n.to_string()))
            .collect();
        assert_eq!(
            s.open(PathBuf::from("a.selaschedule"), too_many),
            Err(Error::Invalid)
        );
        assert_eq!(order(&s), [old], "failed open keeps contents");
        s.open(
            PathBuf::from("Evening.selaschedule"),
            vec![
                stored(pin(1, 1), "A"),
                stored(pin(1, 1), "A"),
                stored(pin(2, 3), "B"),
            ],
        )
        .unwrap();
        assert!(!s.is_dirty());
        assert_eq!(s.name().as_deref(), Some("Evening.selaschedule"));
        assert!(
            s.get(old).is_none(),
            "IDs from another schedule never match"
        );
        assert_eq!(s.versions(), [v(1, 1), v(1, 1), v(2, 3)]);
        let ids = order(&s);
        assert_ne!(ids[0], ids[1]);
        s.clear();
        assert!(!s.is_dirty());
        assert_eq!((s.path(), s.name()), (None, None));
        let fresh = s.push(v(1, 1), "A".into()).unwrap();
        assert!(!ids.contains(&fresh));
    }

    fn themed(name: &str) -> Theme {
        Theme {
            background: Some(crate::background::Background::color([1, 2, 3])),
            ..Theme::new(name)
        }
    }

    #[test]
    fn captured_themes_stick_and_never_dirty_the_schedule() {
        let mut s = Schedule::default();
        let a = s.push(v(1, 1), "A".into()).unwrap();
        s.mark_saved("a.selaschedule".into(), s.pins().collect());
        let first = themed("First");
        assert_eq!(s.capture_theme(a, &first).unwrap().theme, first);
        // A later library theme never replaces the captured snapshot.
        let second = themed("Second");
        assert_eq!(s.capture_theme(a, &second).unwrap().theme, first);
        assert!(!s.capture_theme(a, &second).unwrap().explicit);
        assert!(!s.is_dirty(), "capturing is not an edit");
        assert!(s.capture_theme(EntryId(999), &first).is_none());
    }

    #[test]
    fn explicit_themes_dirty_duplicate_and_reopen_clean() {
        let mut s = Schedule::default();
        let a = s.push(v(1, 1), "A".into()).unwrap();
        let b = s.push(v(2, 1), "B".into()).unwrap();
        s.capture_theme(b, &themed("Library"));
        s.mark_saved("a.selaschedule".into(), s.pins().collect());
        let navy = themed("Navy");
        assert_eq!(s.set_theme(&[a, b], Some(&navy)), 2);
        assert!(s.is_dirty());
        assert_eq!(s.set_theme(&[a, b], Some(&navy)), 0, "already applied");
        assert!(s.get(b).unwrap().theme.as_ref().unwrap().explicit);
        // Another theme with the same look but another name is a change.
        let renamed = Theme {
            name: "Navy 2".into(),
            ..navy.clone()
        };
        assert_eq!(s.set_theme(&[a], Some(&renamed)), 1);
        let copies = s.duplicate(&[a]).unwrap();
        assert_eq!(
            s.get(copies[0]).unwrap().theme,
            s.get(a).unwrap().theme,
            "a duplicate keeps the theme"
        );
        // Clearing drops the snapshot so the library theme is captured again.
        assert_eq!(s.set_theme(&[b], None), 1);
        assert_eq!(s.get(b).unwrap().theme, None);
        // Reopening a file restores snapshots and is clean.
        let items: Vec<_> = s
            .entries()
            .iter()
            .map(|e| StoredItem {
                theme: e.theme.clone(),
                ..stored(
                    Pin {
                        theme: None,
                        ..s.pins().nth(s.index(e.id).unwrap()).unwrap()
                    },
                    &e.title,
                )
            })
            .collect();
        let themes: Vec<_> = s.entries().iter().map(|e| e.theme.clone()).collect();
        s.open("b.selaschedule".into(), items).unwrap();
        assert!(!s.is_dirty());
        let reopened: Vec<_> = s.entries().iter().map(|e| e.theme.clone()).collect();
        assert_eq!(reopened, themes);
    }
    #[test]
    fn a_title_and_note_of_ones_own_are_kept_and_part_of_the_saved_state() {
        let mut s = Schedule::default();
        let a = s.push(v(1, 1), "Amazing Grace".into()).unwrap();
        s.mark_saved("a.selaschedule".into(), s.pins().collect());
        s.set_remarks(a, Remarks::new("  ", "\t"));
        assert!(!s.is_dirty(), "nothing was written");
        s.set_remarks(a, Remarks::new(" Opening ", "Band\nonly"));
        assert!(s.is_dirty());
        let entry = s.get(a).unwrap();
        assert_eq!((entry.name(), entry.note()), ("Opening", "Band only"));
        // A song updated from the library keeps both.
        s.set_version(a, v(1, 2), "Amazing Grace (new)".into());
        assert_eq!(s.get(a).unwrap().name(), "Opening");
        // Swapped or shifted between the two fields, it is another remark.
        let stamp = |title, note| Remarks::new(title, note).map(|r| r.stamp());
        assert_ne!(stamp("a", "b"), stamp("b", "a"));
        assert_ne!(stamp("ab", ""), stamp("a", "b"));
        s.set_remarks(a, Remarks::new("", "Band only"));
        assert_eq!(s.get(a).unwrap().name(), "Amazing Grace (new)");
        // Cut between characters, not inside one.
        let long = Remarks::new(&"é".repeat(MAX_REMARK_BYTES), "").unwrap();
        assert_eq!(long.title().len(), MAX_REMARK_BYTES);
        assert_eq!(
            Remarks::new(&format!("a{}", "é".repeat(MAX_REMARK_BYTES)), "")
                .unwrap()
                .title()
                .len(),
            MAX_REMARK_BYTES - 1
        );
    }

    #[test]
    fn pasted_items_are_copies_in_order_and_all_or_nothing() {
        let (mut s, ids) = six();
        s.set_remarks(ids[4], Remarks::new("", "slow"));
        let cut: Vec<Entry> = [1, 4].map(|i| s.get(ids[i]).unwrap().clone()).into();
        s.remove(ids[1]);
        s.remove(ids[4]);
        let first = s.paste(1, &cut).unwrap();
        assert_eq!(
            order(&s),
            [ids[0], first[0], first[1], ids[2], ids[3], ids[5]]
        );
        assert!(!ids.contains(&first[0]), "a pasted item is a new one");
        assert_eq!(s.get(first[1]).unwrap().note(), "slow");
        assert_eq!(s.paste(usize::MAX, &cut).unwrap().len(), 2, "again");
        while s.entries().len() < MAX_ITEMS - 1 {
            s.push(v(9, 1), "x".into()).unwrap();
        }
        assert_eq!(s.paste(0, &cut), Err(Error::Full));
        assert_eq!(s.entries().len(), MAX_ITEMS - 1);
    }
}
