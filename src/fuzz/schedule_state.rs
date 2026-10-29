//! Command-sequence fuzzing of schedule editing (M5-02): `schedule::Schedule`
//! against a plain `Vec` model, under random inserts, removals, moves, group
//! moves, duplication, re-pinning, saves, opens, restores and navigation.
//!
//! Invariants, checked after every command:
//! - order and contents match the model exactly; entry IDs are unique and
//!   never reused, even across `open`/`clear`/`restore`;
//! - the 32-entry cap refuses growth (`Error::Full`) without changing
//!   anything, and `open`/`restore` past it are `Invalid` and keep the
//!   current document (including its `document` counter);
//! - `is_dirty` is exactly "pins differ from the baseline";
//! - `document` bumps only on `open`, `clear` and `restore`;
//! - `neighbor` follows the model, stops at the ends and never wraps.
use super::config;
use crate::arrangement::VariantId;
use crate::schedule::{EntryId, Pin, Schedule};
use crate::storage::{Id, MAX_ITEMS, Version};
use proptest::prelude::*;
use proptest::sample::Index;
use std::collections::HashSet;
use std::path::PathBuf;

fn version(n: u8, revision: i64) -> Version {
    Version {
        id: Id([n; 16]),
        revision,
    }
}

fn arrangement(n: u8) -> VariantId {
    VariantId(Id([n ^ 0xa5; 16]))
}

/// The model entry: pinned revision and chosen arrangement (song items
/// only; themes and scripture items have their own suites).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Item {
    version: Version,
    arrangement: Option<VariantId>,
}

impl Item {
    fn pin(&self) -> Pin {
        Pin {
            version: self.version,
            arrangement: self.arrangement,
            theme: None,
        }
    }
}

#[derive(Clone, Debug)]
enum Cmd {
    Insert(u8, u8),
    Push(u8),
    Remove(Index),
    MoveTo(Index, u8),
    MoveBy(Index, bool),
    /// Every set bit of the mask selects the entry at that index.
    Duplicate(u64),
    MoveGroup(u64, u8),
    MoveGroupBy(u64, bool),
    SetVersion(Index, u8, u8),
    SetArrangement(Index, Option<u8>),
    /// Navigate from the entry at the index (or none), checking the answer.
    Neighbor(Option<Index>, bool),
    /// Save the current pins to a file (the baseline moves here).
    Save,
    /// Open a file with this many generated items (may exceed the cap).
    Open(u8),
    Clear,
    /// Restore a revision: generated items and a separate baseline.
    Restore(u8, u8),
}

fn command() -> impl Strategy<Value = Cmd> {
    prop_oneof![
        5 => (any::<u8>(), any::<u8>()).prop_map(|(at, rev)| Cmd::Insert(at, rev)),
        3 => any::<u8>().prop_map(Cmd::Push),
        3 => any::<Index>().prop_map(Cmd::Remove),
        2 => (any::<Index>(), any::<u8>()).prop_map(|(i, to)| Cmd::MoveTo(i, to)),
        1 => (any::<Index>(), any::<bool>()).prop_map(|(i, up)| Cmd::MoveBy(i, up)),
        2 => any::<u64>().prop_map(Cmd::Duplicate),
        2 => (any::<u64>(), any::<u8>()).prop_map(|(m, before)| Cmd::MoveGroup(m, before)),
        1 => (any::<u64>(), any::<bool>()).prop_map(|(m, up)| Cmd::MoveGroupBy(m, up)),
        1 => (any::<Index>(), any::<u8>(), 1u8..9)
            .prop_map(|(i, n, rev)| Cmd::SetVersion(i, n, rev)),
        1 => (any::<Index>(), proptest::option::of(any::<u8>()))
            .prop_map(|(i, a)| Cmd::SetArrangement(i, a)),
        2 => (proptest::option::of(any::<Index>(),), any::<bool>())
            .prop_map(|(i, fwd)| Cmd::Neighbor(i, fwd)),
        1 => Just(Cmd::Save),
        1 => (0u8..36).prop_map(Cmd::Open),
        1 => Just(Cmd::Clear),
        1 => (0u8..36, 0u8..36).prop_map(|(items, base)| Cmd::Restore(items, base)),
    ]
}

fn generated(count: u8, salt: u8) -> Vec<Item> {
    (0..count)
        .map(|i| Item {
            version: version(i ^ salt, 1 + i64::from(i % 3)),
            arrangement: (i % 2 == 0).then(|| arrangement(i)),
        })
        .collect()
}

struct World {
    schedule: Schedule,
    model: Vec<Item>,
    ids: Vec<EntryId>,
    baseline: Vec<Pin>,
    path: Option<PathBuf>,
    document: u64,
    /// Every entry ID ever allocated: none may come back.
    history: HashSet<EntryId>,
    log: Vec<String>,
}

impl World {
    fn new() -> Self {
        Self {
            schedule: Schedule::default(),
            model: Vec::new(),
            ids: Vec::new(),
            baseline: Vec::new(),
            path: None,
            document: 0,
            history: HashSet::new(),
            log: Vec::new(),
        }
    }

    /// Freshly allocated IDs must never have been seen before.
    fn record(&mut self, ids: &[EntryId]) {
        for id in ids {
            assert!(
                self.history.insert(*id),
                "entry ID reused\n{}",
                self.log.join("\n")
            );
        }
    }

    fn insert(&mut self, at: usize, rev: u8) {
        let len = self.model.len();
        let item = Item {
            version: version(rev, 1 + i64::from(rev % 3)),
            arrangement: None,
        };
        let result = self
            .schedule
            .insert(at, item.version, format!("Song {rev}"));
        if len >= MAX_ITEMS {
            assert_eq!(result, Err(crate::schedule::Error::Full));
            assert_eq!(self.model.len(), len, "a refused insert changes nothing");
            return;
        }
        let id = result.unwrap();
        self.record(&[id]);
        let at = at.min(len);
        self.model.insert(at, item);
        self.ids.insert(at, id);
    }

    fn selected(&self, mask: u64) -> Vec<EntryId> {
        self.ids
            .iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << (i % 64)) != 0)
            .map(|(_, id)| *id)
            .collect()
    }

    /// Model and schedule agree, and the bookkeeping invariants hold.
    fn check(&mut self) {
        let context = || self.log.join("\n");
        let entries = self.schedule.entries();
        assert_eq!(entries.len(), self.model.len(), "length\n{}", context());
        assert!(entries.len() <= MAX_ITEMS);
        let unique: HashSet<_> = entries.iter().map(|e| e.id).collect();
        assert_eq!(
            unique.len(),
            entries.len(),
            "duplicate entry IDs\n{}",
            context()
        );
        for (entry, item) in entries.iter().zip(&self.model) {
            assert_eq!(entry.version, item.version, "order\n{}", context());
            assert_eq!(entry.arrangement, item.arrangement);
            assert_eq!(entry.scripture, None);
        }
        assert_eq!(
            self.schedule.pins().collect::<Vec<_>>(),
            self.model.iter().map(Item::pin).collect::<Vec<_>>()
        );
        assert_eq!(
            self.schedule.is_dirty(),
            self.schedule.pins().ne(self.baseline.iter().copied()),
            "is_dirty\n{}",
            context()
        );
        assert_eq!(self.schedule.baseline(), &self.baseline[..]);
        assert_eq!(self.schedule.path(), self.path.as_deref());
        assert_eq!(
            self.schedule.document(),
            self.document,
            "document\n{}",
            context()
        );
        // The parallel ID list is the schedule's order.
        assert_eq!(self.ids, entries.iter().map(|e| e.id).collect::<Vec<_>>());
    }

    fn cmd(&mut self, cmd: &Cmd) {
        self.log.push(format!("{cmd:?}"));
        let len = self.model.len();
        match cmd {
            Cmd::Insert(at, rev) => self.insert(usize::from(*at), *rev),
            Cmd::Push(rev) => self.insert(usize::MAX, *rev),
            Cmd::Remove(i) if len > 0 => {
                let at = i.index(len);
                let entry = self.schedule.remove(self.ids[at]).unwrap();
                let item = self.model.remove(at);
                self.ids.remove(at);
                assert_eq!(entry.version, item.version);
            }
            Cmd::MoveTo(i, to) if len > 0 => {
                let from = i.index(len);
                let changed = self.schedule.move_to(self.ids[from], usize::from(*to));
                let to = usize::from(*to).min(len - 1);
                assert_eq!(changed, from != to);
                if from != to {
                    let item = self.model.remove(from);
                    self.model.insert(to, item);
                    let id = self.ids.remove(from);
                    self.ids.insert(to, id);
                }
            }
            Cmd::MoveBy(i, up) if len > 0 => {
                let at = i.index(len);
                let changed = self.schedule.move_by(self.ids[at], *up);
                let to = if *up {
                    at.checked_sub(1)
                } else {
                    (at + 1 < len).then_some(at + 1)
                };
                assert_eq!(changed, to.is_some());
                if let Some(to) = to {
                    self.model.swap(at, to);
                    self.ids.swap(at, to);
                }
            }
            Cmd::Duplicate(mask) => {
                let selected = self.selected(*mask);
                let result = self.schedule.duplicate(&selected);
                // Originals by ID: their indices shift as copies land.
                let originals: Vec<EntryId> = self
                    .ids
                    .iter()
                    .filter(|id| selected.contains(id))
                    .copied()
                    .collect();
                if len + originals.len() > MAX_ITEMS {
                    assert_eq!(result, Err(crate::schedule::Error::Full));
                    return;
                }
                let copies = result.unwrap();
                self.record(&copies);
                assert_eq!(copies.len(), originals.len());
                for (copy, original) in copies.iter().zip(&originals) {
                    let at = self.ids.iter().position(|x| x == original).unwrap();
                    let item = self.model[at];
                    self.model.insert(at + 1, item);
                    self.ids.insert(at + 1, *copy);
                }
                for copy in &copies {
                    let at = self.ids.iter().position(|id| id == copy).unwrap();
                    let before = &self.ids[..at];
                    assert!(
                        before.iter().any(|id| self.model
                            [self.ids.iter().position(|x| x == id).unwrap()]
                            == self.model[at]
                            && *id != *copy),
                        "a copy sits after its original"
                    );
                }
            }
            Cmd::MoveGroup(mask, before) => {
                let selected = self.selected(*mask);
                let before = usize::from(*before).min(len);
                let chosen: HashSet<_> = selected.iter().collect();
                let landing = self.ids[..before]
                    .iter()
                    .filter(|id| !chosen.contains(id))
                    .count();
                let (group, rest): (Vec<_>, Vec<_>) = self
                    .model
                    .iter()
                    .zip(&self.ids)
                    .partition(|(_, id)| chosen.contains(id));
                let changed = self.schedule.move_group(&selected, before);
                if group.is_empty() {
                    assert!(!changed);
                    return;
                }
                let (mut rest_m, mut rest_i): (Vec<_>, Vec<_>) = rest.into_iter().unzip();
                let (tail_m, tail_i) = (rest_m.split_off(landing), rest_i.split_off(landing));
                let (group_m, group_i): (Vec<_>, Vec<_>) = group.into_iter().unzip();
                // Compare entry IDs, not items: two entries can be equal.
                let was = self.ids.clone();
                self.model = rest_m.into_iter().chain(group_m).chain(tail_m).collect();
                self.ids = rest_i.into_iter().chain(group_i).chain(tail_i).collect();
                assert_eq!(changed, self.ids != was);
            }
            Cmd::MoveGroupBy(mask, up) => {
                let selected: HashSet<_> = self.selected(*mask).into_iter().collect();
                let changed = self
                    .schedule
                    .move_group_by(&selected.iter().copied().collect::<Vec<_>>(), *up);
                let mut model_changed = false;
                let order: Vec<usize> = if *up {
                    (0..len).collect()
                } else {
                    (0..len).rev().collect()
                };
                for index in order {
                    if !selected.contains(&self.ids[index]) {
                        continue;
                    }
                    let neighbour = if *up {
                        index.checked_sub(1)
                    } else {
                        (index + 1 < len).then_some(index + 1)
                    };
                    if let Some(other) = neighbour
                        && !selected.contains(&self.ids[other])
                    {
                        self.model.swap(index, other);
                        self.ids.swap(index, other);
                        model_changed = true;
                    }
                }
                assert_eq!(changed, model_changed);
            }
            Cmd::SetVersion(i, n, rev) if len > 0 => {
                let at = i.index(len);
                let version = version(*n, 1 + i64::from(rev % 3));
                assert!(
                    self.schedule
                        .set_version(self.ids[at], version, String::new())
                );
                self.model[at].version = version;
            }
            Cmd::SetArrangement(i, a) if len > 0 => {
                let at = i.index(len);
                let wanted = a.map(|n| arrangement(n));
                assert!(self.schedule.set_arrangement(self.ids[at], wanted));
                self.model[at].arrangement = wanted;
            }
            Cmd::Neighbor(from, forward) => {
                let from = from.filter(|_| len > 0).map(|i| self.ids[i.index(len)]);
                let answer = self.schedule.neighbor(from, *forward);
                let at = from.and_then(|id| self.ids.iter().position(|x| *x == id));
                let target = match (at, forward) {
                    (Some(i), true) => Some(i + 1).filter(|t| *t < len),
                    (Some(i), false) => i.checked_sub(1),
                    (None, true) => (len > 0).then_some(0),
                    (None, false) => len.checked_sub(1),
                };
                assert_eq!(
                    answer,
                    target.map(|t| self.ids[t]),
                    "neighbor\n{:?}",
                    self.log.join("\n")
                );
            }
            Cmd::Save => {
                let path = PathBuf::from("/services/Sunday.selaschedule");
                let pins: Vec<Pin> = self.model.iter().map(Item::pin).collect();
                self.schedule.mark_saved(path.clone(), pins.clone());
                self.path = Some(path);
                self.baseline = pins;
            }
            Cmd::Open(count) => {
                let items: Vec<_> = generated(*count, 3)
                    .into_iter()
                    .map(|item| {
                        (
                            item.pin(),
                            format!("Song {}", item.version.revision),
                            None,
                            None,
                        )
                    })
                    .collect();
                let result = self
                    .schedule
                    .open_items(PathBuf::from("/services/Opened.selaschedule"), items);
                if usize::from(*count) > MAX_ITEMS {
                    assert_eq!(result, Err(crate::schedule::Error::Invalid));
                    return;
                }
                result.unwrap();
                self.document += 1;
                self.model = generated(*count, 3);
                self.ids = self.schedule.entries().iter().map(|e| e.id).collect();
                self.record(&self.ids.clone());
                self.baseline = self.model.iter().map(Item::pin).collect();
                self.path = Some(PathBuf::from("/services/Opened.selaschedule"));
                assert!(!self.schedule.is_dirty());
            }
            Cmd::Clear => {
                self.schedule.clear();
                self.document += 1;
                self.model.clear();
                self.ids.clear();
                self.baseline.clear();
                self.path = None;
            }
            Cmd::Restore(count, base) => {
                let items: Vec<_> = generated(*count, 5)
                    .into_iter()
                    .map(|item| {
                        (
                            item.pin(),
                            format!("Song {}", item.version.revision),
                            None,
                            None,
                        )
                    })
                    .collect();
                let baseline: Vec<Pin> = generated(*base, 9).iter().map(Item::pin).collect();
                let result = self.schedule.restore(
                    Some(PathBuf::from("/services/Restored.selaschedule")),
                    items,
                    baseline.clone(),
                );
                if usize::from(*count) > MAX_ITEMS || usize::from(*base) > MAX_ITEMS {
                    assert_eq!(result, Err(crate::schedule::Error::Invalid));
                    return;
                }
                result.unwrap();
                self.document += 1;
                self.model = generated(*count, 5);
                self.ids = self.schedule.entries().iter().map(|e| e.id).collect();
                self.record(&self.ids.clone());
                self.baseline = baseline;
                self.path = Some(PathBuf::from("/services/Restored.selaschedule"));
            }
            _ => {}
        }
        self.check();
    }
}

proptest! {
    #![proptest_config(config(
        0x5e1a_0c23,
        256,
        "tests/fixtures/fuzz/schedule_state.proptest-regressions",
    ))]

    #[test]
    fn schedule_editing_follows_a_vec_model(commands in proptest::collection::vec(command(), 1..200)) {
        let mut world = World::new();
        for cmd in &commands {
            world.cmd(cmd);
        }
    }
}
