//! Check Schedule for changes… (M1-09c, EW8-OBS-110): which songs and
//! presentations of a schedule the library does not have, or has otherwise,
//! and what the operator takes over from them.
use super::*;
use crate::{deck, look};
use std::cmp::Reverse;

/// Songs of the library that one item is weighed against, the nearest first.
const MAX_CANDIDATES: usize = 16;
/// More of them are only looked at to find the item itself: every new
/// presentation starts with the same title.
const MAX_SAME: usize = 256;

/// What the library has for an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub version: Version,
    pub song: Song,
    pub wish: Wish,
}

/// A song or presentation of a schedule that the library has otherwise, or not
/// at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub version: Version,
    pub song: Song,
    pub wish: Wish,
    pub resource: Option<Resource>,
    /// The item is an earlier revision of it, not something else.
    pub older: bool,
    /// The item was made from it: it has slides of it. Otherwise they share a
    /// title and maybe words, as last week's announcements do with this week's.
    pub related: bool,
    /// An item listed before this one that is the same.
    pub twin: Option<Version>,
}

/// An item that goes into the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakeOver {
    /// The item's song.
    pub version: Version,
    /// The song it replaces; `None` adds one.
    pub replace: Option<Version>,
    /// Import only lyrics for songs: not its look.
    pub only_lyrics: bool,
}

/// The song with ids that only say which slide is which, to compare what it is
/// and not where it was made.
fn plain_ids(song: &Song) -> Song {
    let mut song = song.clone();
    let id = |index: usize| Id((index as u128).to_le_bytes());
    let places: HashMap<Id, SectionId> = song
        .sections
        .iter()
        .enumerate()
        .map(|(index, section)| (section.id.0, SectionId(id(index))))
        .collect();
    for section in &mut song.sections {
        section.id = places[&section.id.0];
        section.lyrics = section.lyrics.replace("\r\n", "\n");
    }
    for (index, variant) in song.variants.iter_mut().enumerate() {
        variant.id = VariantId(id(index));
        for (index, occurrence) in variant.occurrences.iter_mut().enumerate() {
            occurrence.id = OccurrenceId(id(index));
            if let Some(place) = places.get(&occurrence.section.0) {
                occurrence.section = *place;
            }
        }
    }
    song
}

/// What each slide shows, to find the same ones in another song: its words, or
/// the picture of a slide without any.
fn contents(song: &Song) -> Vec<(String, Option<Background>)> {
    let content = |section: &Section| {
        let picture = deck::picture(section, song.master.as_ref()).cloned();
        (batch::words(&section.said()), picture)
    };
    let shown = song.sections.iter().map(content);
    shown
        .filter(|(w, p)| !w.is_empty() || p.is_some())
        .collect()
}

/// How many slides the two have in common.
fn same_slides(a: &Song, b: &Song) -> usize {
    let (a, mut left) = (contents(a), contents(b));
    let found = |slide: &(String, Option<Background>)| {
        let at = left.iter().position(|other| other == slide);
        at.map(|at| left.swap_remove(at)).is_some()
    };
    a.iter().map(found).filter(|same| *same).count()
}

/// For each slide of `song` the one of `resource` it was: by identity, else, as
/// in a song from another computer, by its words, then its label, then its place.
fn origins(song: &Song, resource: &Song) -> Vec<Option<usize>> {
    let of = |s: &Section| resource.sections.iter().position(|was| was.id == s.id);
    let mut from: Vec<Option<usize>> = song.sections.iter().map(of).collect();
    let mut taken = vec![false; resource.sections.len()];
    for at in from.iter().flatten() {
        taken[*at] = true;
    }
    let words = |s: &Section| batch::words(&s.said());
    let label = |s: &Section| s.label.trim().to_lowercase();
    type Same<'a> = &'a dyn Fn((usize, &Section), (usize, &Section)) -> bool;
    let rules: [Same; 3] = [
        &|(_, a), (_, b)| !words(a).is_empty() && words(a) == words(b),
        &|(_, a), (_, b)| !label(a).is_empty() && label(a) == label(b),
        &|(at, _), (other, _)| at == other,
    ];
    for same in rules {
        for (at, section) in song.sections.iter().enumerate() {
            if from[at].is_some() || look::is_picture(section) {
                continue;
            }
            let mut others = resource.sections.iter().enumerate();
            let found = others.position(|(other, was)| {
                !taken[other] && !look::is_picture(was) && same((at, section), (other, was))
            });
            if let Some(found) = found {
                (from[at], taken[found]) = (Some(found), true);
            }
        }
    }
    from
}

/// The words of `song` in the look of `resource`, slide by slide. A slide keeps
/// the identity it has in the library, and with it the arrangements there that
/// still have all their slides, unless the song brings its own.
fn words_into(song: Song, resource: &Song) -> Song {
    let from = origins(&song, resource);
    let was = |at: Option<usize>| at.map(|at| &resource.sections[at]);
    let old = song.sections.iter().map(|section| section.id.0);
    let ids: HashMap<Id, SectionId> = old
        .zip(&from)
        .filter_map(|(id, at)| Some((id, was(*at)?.id)))
        .collect();
    let sections = song.sections.into_iter().zip(&from);
    let sections: Vec<Section> = sections
        .map(|(mut section, at)| {
            // A picture is what the slide shows, not a look.
            if !look::is_picture(&section) {
                let was = was(*at);
                section.format = was.map(|s| s.format.clone()).unwrap_or_default();
                section.background = was.and_then(|s| s.background.clone());
                section.elements = was.map(|s| s.elements.clone()).unwrap_or_default();
            }
            section.id = ids.get(&section.id.0).copied().unwrap_or(section.id);
            section
        })
        .collect();
    let mut variants = song.variants;
    for occurrence in variants.iter_mut().flat_map(|v| &mut v.occurrences) {
        let id = occurrence.section;
        occurrence.section = ids.get(&id.0).copied().unwrap_or(id);
    }
    if variants.is_empty() {
        let has = |id: SectionId| sections.iter().any(|section| section.id == id);
        let whole = |v: &&Variant| v.occurrences.iter().all(|o| has(o.section));
        variants = resource.variants.iter().filter(whole).cloned().collect();
    }
    Song {
        sections,
        variants,
        ..resource.clone()
    }
}

/// A song of the library that may be the one an item was.
#[derive(Clone, Copy)]
struct Candidate {
    version: Version,
    /// How many slides of the item are its own.
    shared: usize,
    titled: bool,
}

impl Candidate {
    /// One that shares slides is nearer than any other; of several, one that
    /// also has the title.
    fn near(&self) -> (bool, bool, usize) {
        (self.shared > 0, self.titled, self.shared)
    }
}

/// What a title is compared by; one without letters by what it has.
fn title_of(title: &str) -> String {
    let key = batch::title_key(title);
    if key.is_empty() {
        title.trim().to_owned()
    } else {
        key
    }
}

impl Repository {
    /// The songs and presentations among `versions` that the library does not
    /// have as they are, each once and in their order.
    pub fn check_schedule(&self, versions: &[Version]) -> Result<Vec<Checked>> {
        if versions.len() > MAX_ITEMS {
            return Err(Error::Invalid);
        }
        let mut found = Vec::new();
        let mut strangers = Vec::new();
        for (index, version) in versions.iter().enumerate() {
            if versions[..index].contains(version) {
                continue;
            }
            let song = self.song(*version)?;
            let head: Option<i64> = self
                .db
                .query_row(
                    "SELECT head FROM songs WHERE id=? AND deleted=0",
                    params![&version.id.0[..]],
                    |r| r.get(0),
                )
                .optional()?;
            let resource = head.map(|revision| {
                let id = version.id;
                (Version { id, revision }, true)
            });
            if resource.is_none() {
                strangers.push(found.len());
            }
            found.push((*version, song, resource));
        }
        let candidates = self.candidates(strangers.iter().map(|at| &found[*at].1))?;
        for (at, candidates) in strangers.into_iter().zip(candidates) {
            let (_, song, resource) = &mut found[at];
            *resource = self.closest(song, candidates)?;
        }
        let mut checked = Vec::new();
        let mut listed: Vec<(Song, Version)> = Vec::new();
        for (version, song, resource) in found {
            // The library's newest revision.
            if resource.is_some_and(|(head, _)| head == version) {
                continue;
            }
            let related = resource.is_some_and(|(_, related)| related);
            let resource = resource.map(|(v, _)| self.resource(v)).transpose()?;
            let plain = plain_ids(&song);
            if resource
                .as_ref()
                .is_some_and(|r| plain_ids(&r.song) == plain)
            {
                continue;
            }
            let twin = listed.iter().find(|(other, _)| *other == plain);
            let twin = twin.map(|(_, version)| *version);
            listed.push((plain, version));
            checked.push(Checked {
                wish: self.theme_wish(version.id)?,
                older: resource
                    .as_ref()
                    .is_some_and(|r| r.version.id == version.id),
                related,
                twin,
                version,
                song,
                resource,
            });
        }
        Ok(checked)
    }

    fn resource(&self, version: Version) -> Result<Resource> {
        Ok(Resource {
            version,
            song: self.song(version)?,
            wish: self.theme_wish(version.id)?,
        })
    }

    /// For each song, what the library has that shares slides with it, or its
    /// title and kind, the nearest first. An edited copy may have become the
    /// other kind: a presentation with words on a slide is none any more.
    fn candidates<'a>(&self, songs: impl Iterator<Item = &'a Song>) -> Result<Vec<Vec<Candidate>>> {
        let mut by_section: HashMap<Id, Vec<usize>> = HashMap::new();
        let mut by_title: HashMap<String, Vec<usize>> = HashMap::new();
        let mut decks = Vec::new();
        for (at, song) in songs.enumerate() {
            decks.push(deck::is_presentation(song));
            let ids = song.sections.iter().map(|section| section.id);
            for id in ids.filter(|id| deck::says_origin(*id)) {
                by_section.entry(id.0).or_default().push(at);
            }
            by_title.entry(title_of(&song.title)).or_default().push(at);
        }
        let mut found = vec![HashMap::<Id, Candidate>::new(); decks.len()];
        if decks.is_empty() {
            return Ok(Vec::new());
        }
        let same_kind = |at: usize, kind: i64| decks[at] == (kind == KIND_PRESENTATION);
        let new = |id: Id, revision: i64| Candidate {
            version: Version { id, revision },
            shared: 0,
            titled: false,
        };
        let mut statement = self.db.prepare_cached(
            "SELECT s.id,s.head,x.section FROM songs s JOIN section_ids x ON x.song=s.id AND x.revision=s.head WHERE s.deleted=0",
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let section = read_id(row.get(2)?)?;
            let (id, revision) = (read_id(row.get(0)?)?, row.get(1)?);
            for at in by_section.get(&section).into_iter().flatten() {
                let song = found[*at].entry(id).or_insert(new(id, revision));
                song.shared += 1;
            }
        }
        let mut statement = self.db.prepare_cached(
            "SELECT s.id,s.head,s.kind,f.title FROM songs s JOIN search_rows m ON m.song=s.id JOIN song_search f ON f.rowid=m.row WHERE s.deleted=0",
        )?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let title: String = row.get(3)?;
            let (id, revision, kind) = (read_id(row.get(0)?)?, row.get(1)?, row.get(2)?);
            for at in by_title.get(&title_of(&title)).into_iter().flatten() {
                if same_kind(*at, kind) {
                    let song = found[*at].entry(id).or_insert(new(id, revision));
                    song.titled = true;
                }
            }
        }
        let sorted = found.into_iter().map(|songs| {
            let mut songs: Vec<Candidate> = songs.into_values().collect();
            songs.sort_by_key(|c| (Reverse(c.near()), c.version.id.0));
            songs.truncate(MAX_SAME);
            songs
        });
        Ok(sorted.collect())
    }

    /// The candidate that is the same song, else the one it was made from: that
    /// has slides of it, then its title, then most of its slides, then most that
    /// look the same. When two are as near it is neither. False with one that
    /// has none of its slides.
    fn closest(&self, song: &Song, candidates: Vec<Candidate>) -> Result<Option<(Version, bool)>> {
        let wanted = plain_ids(song);
        let mut best = None;
        let mut tied = false;
        for (at, candidate) in candidates.into_iter().enumerate() {
            let has = self.song(candidate.version)?;
            if plain_ids(&has) == wanted {
                return Ok(Some((candidate.version, true)));
            }
            if at >= MAX_CANDIDATES {
                continue;
            }
            let near = (candidate.near(), same_slides(song, &has));
            let found = (candidate.version, candidate.shared > 0);
            match &best {
                Some((nearest, _)) if near < *nearest => {}
                Some((nearest, _)) if near == *nearest => tied = true,
                _ => (best, tied) = (Some((near, found)), false),
            }
        }
        Ok(best.filter(|_| !tied).map(|(_, found)| found))
    }

    /// Adds items to the library or replaces what it has for them, all or
    /// none. Returns the library's versions in the order of `takes`. A song that
    /// changed since the check is a `Conflict`.
    pub fn take_over(&mut self, takes: &[TakeOver]) -> Result<Vec<Version>> {
        if takes.len() > MAX_ITEMS {
            return Err(Error::Invalid);
        }
        let mut writes = Vec::with_capacity(takes.len());
        for take in takes {
            let song = self.song(take.version)?;
            let deck = deck::is_presentation(&song);
            let song = match (take.only_lyrics && !deck, take.replace) {
                (false, _) => song,
                (true, None) => look::plain(&song),
                (true, Some(resource)) => words_into(song, &self.song(resource)?),
            };
            song.validate()?;
            let theme = match take.replace {
                None if !take.only_lyrics => self.song_theme(take.version.id)?,
                _ => None,
            };
            writes.push((song, deck, theme, take.replace));
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut saved = Vec::with_capacity(writes.len());
        for (song, deck, theme, replace) in writes {
            let version = write_song(&tx, replace, &song)?;
            if deck && replace.is_none() {
                tx.execute(
                    "UPDATE songs SET kind=? WHERE id=?",
                    params![KIND_PRESENTATION, &version.id.0[..]],
                )?;
            }
            if let Some(theme) = theme {
                tx.execute(
                    "INSERT OR REPLACE INTO song_themes VALUES(?,?)",
                    params![&version.id.0[..], &theme.0[..]],
                )?;
            }
            saved.push(version);
        }
        tx.commit()?;
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str, slides: &[&str]) -> Song {
        Song {
            masters: Default::default(),
            title: title.into(),
            authors: String::new(),
            copyright: String::new(),
            license: String::new(),
            administrator: String::new(),
            song_number: String::new(),
            sections: slides
                .iter()
                .map(|lyrics| Section {
                    elements: Default::default(),
                    id: SectionId::allocate(),
                    label: String::new(),
                    lyrics: (*lyrics).into(),
                    format: SlideFormat::default(),
                    background: None,
                })
                .collect(),
            variants: Vec::new(),
            master: None,
            looping: false,
        }
    }

    fn library() -> (tempfile::TempDir, Repository) {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::open(&dir.path().join("library.sqlite")).unwrap();
        (dir, repo)
    }

    /// As a schedule file or Edit Item… stores a song.
    fn item(repo: &mut Repository, song: &Song) -> Version {
        let elsewhere = Version {
            id: Id([9; 16]),
            revision: 1,
        };
        repo.import_hidden(elsewhere, song).unwrap()
    }

    fn resources(repo: &Repository, versions: &[Version]) -> Vec<(Version, Option<Version>, bool)> {
        let checked = repo.check_schedule(versions).unwrap();
        let row = |c: &Checked| (c.version, c.resource.as_ref().map(|r| r.version), c.older);
        checked.iter().map(row).collect()
    }

    #[test]
    fn only_what_the_library_has_otherwise_is_listed_once() {
        let (_dir, mut repo) = library();
        let grace = song("Grace", &["one", "two"]);
        let first = repo.save_song(None, grace.clone()).unwrap();
        assert!(resources(&repo, &[first, first]).is_empty());

        let mut newer = grace.clone();
        newer.sections[1].lyrics = "TWO".into();
        let head = repo.save_song(Some(first), newer.clone()).unwrap();
        // The same song from another computer has other ids and line ends.
        let mut foreign = song("Grace", &["one", "TWO"]);
        assert_ne!(foreign.sections[0].id, grace.sections[0].id);
        newer.sections[0].lyrics = "one\nmore".into();
        let head = repo.save_song(Some(head), newer.clone()).unwrap();
        foreign.sections[0].lyrics = "one\r\nmore".into();
        let same = item(&mut repo, &foreign);
        foreign.sections[1].lyrics = "three".into();
        let other = item(&mut repo, &foreign);
        let unknown = item(&mut repo, &song("Unknown", &["words"]));
        assert_eq!(
            resources(&repo, &[first, same, other, other, head, unknown]),
            [
                (first, Some(head), true),
                (other, Some(head), false),
                (unknown, None, false)
            ]
        );
        // A song deleted from the library since is not in it.
        repo.delete_song(head).unwrap();
        assert_eq!(resources(&repo, &[first]), [(first, None, false)]);
    }

    #[test]
    fn an_edited_item_belongs_to_the_song_its_slides_come_from() {
        let (_dir, mut repo) = library();
        let one = song("Grace", &["one", "two"]);
        let two = song("Grace", &["three", "four"]);
        repo.save_song(None, one).unwrap();
        let second = repo.save_song(None, two.clone()).unwrap();
        repo.save_song(None, song("Grace", &["five"])).unwrap();
        let mut edited = two;
        edited.title = "Another name".into();
        edited.sections[0].lyrics = "THREE".into();
        let edited = item(&mut repo, &edited);
        // Its title alone could be any of the three.
        let foreign = item(&mut repo, &song("Grace", &["six"]));
        assert_eq!(
            resources(&repo, &[edited, foreign]),
            [(edited, Some(second), false), (foreign, None, false)]
        );
    }

    #[test]
    fn items_are_added_or_replace_a_song_with_or_without_their_look() {
        let (_dir, mut repo) = library();
        let red = Background::color([200, 0, 0]);
        let blue = Background::color([0, 0, 200]);
        let mut grace = song("Grace", &["one", "two"]);
        grace.authors = "Newton".into();
        grace.sections[0].background = Some(red.clone());
        let head = repo.save_song(None, grace.clone()).unwrap();
        let mut edited = grace.clone();
        edited.authors = "Somebody".into();
        edited.sections[0].lyrics = "ONE".into();
        edited.sections[0].background = Some(blue.clone());
        edited.sections[1].background = Some(blue.clone());
        edited.master = Some(blue.clone());
        let edited = item(&mut repo, &edited);
        let take = |replace, only_lyrics| TakeOver {
            version: edited,
            replace,
            only_lyrics,
        };

        let saved = repo.take_over(&[take(Some(head), true)]).unwrap();
        let lyrics = repo.song(saved[0]).unwrap();
        assert_eq!(saved[0].id, head.id);
        assert_eq!(
            (&*lyrics.authors, &*lyrics.sections[0].lyrics),
            ("Newton", "ONE")
        );
        assert_eq!(lyrics.sections[0].background, Some(red));
        assert_eq!(
            (&lyrics.sections[1].background, &lyrics.master),
            (&None, &None)
        );

        // The check is older than the song now.
        assert_eq!(
            repo.take_over(&[take(None, false), take(Some(head), false)]),
            Err(Error::Conflict)
        );
        let titles = |repo: &Repository| repo.library(SongOrder::default()).unwrap().len();
        assert_eq!(titles(&repo), 1, "none of them was stored");

        let whole = repo.take_over(&[take(Some(saved[0]), false)]).unwrap();
        assert_eq!(repo.song(whole[0]).unwrap(), repo.song(edited).unwrap());
        assert!(resources(&repo, &[edited]).is_empty());

        let added = repo.take_over(&[take(None, true)]).unwrap();
        let plain = repo.song(added[0]).unwrap();
        assert!(plain.master.is_none() && plain.sections.iter().all(|s| s.background.is_none()));
        assert_eq!(titles(&repo), 2);
    }

    #[test]
    fn an_added_item_keeps_its_theme_and_pictures_become_a_presentation() {
        let (_dir, mut repo) = library();
        let mut theme = Theme::new("Navy");
        theme.id = ThemeId([3; 16]);
        repo.save_theme(&theme).unwrap();
        let grace = repo.save_song(None, song("Grace", &["one"])).unwrap();
        repo.set_song_theme(grace.id, Some(theme.id)).unwrap();
        let mut edited = repo.song(grace).unwrap();
        edited.sections[0].lyrics = "ONE".into();
        let edited = repo.import_item(grace, &edited).unwrap();
        let mut pictures = song("Announcements", &["", ""]);
        let image = crate::background::ImageRef {
            name: "Moon.png".into(),
            sha256: [1; 32],
        };
        pictures.master = Some(Background {
            fill: crate::background::Fill::Media(Some(image)),
            ..Background::color([0; 3])
        });
        let pictures = item(&mut repo, &pictures);
        let add = |version| TakeOver {
            version,
            replace: None,
            only_lyrics: false,
        };
        // Only a song has lyrics to take alone.
        let deck = TakeOver {
            only_lyrics: true,
            ..add(pictures)
        };
        let saved = repo.take_over(&[add(edited), deck]).unwrap();
        assert_eq!(repo.song_theme(saved[0].id).unwrap(), Some(theme.id));
        assert_eq!(repo.presentations().unwrap()[0].0, saved[1]);
        assert_eq!(repo.presentations().unwrap().len(), 1);
        assert!(repo.song(saved[1]).unwrap().master.is_some());
        assert!(resources(&repo, &[edited, pictures]).is_empty());
        let words = TakeOver {
            only_lyrics: true,
            ..add(edited)
        };
        let saved = repo.take_over(&[words]).unwrap();
        assert_eq!(repo.song_theme(saved[0].id).unwrap(), None);
    }

    fn media(n: u8, name: &str) -> Song {
        let mut song = song(name, &[""]);
        song.sections[0].id = deck::MEDIA_SLIDE;
        song.sections[0].background = Some(Background::image(crate::background::ImageRef {
            name: format!("{name}.png"),
            sha256: [n; 32],
        }));
        song
    }

    fn pictures(title: &str, files: std::ops::Range<u8>) -> Song {
        let files: Vec<Song> = files.map(|n| media(n, &format!("File {n}"))).collect();
        deck::join(title, &files.iter().collect::<Vec<_>>()).unwrap()
    }

    fn add(version: Version) -> TakeOver {
        TakeOver {
            version,
            replace: None,
            only_lyrics: false,
        }
    }

    /// Slides of files have the same identities in every presentation, and a
    /// title says little: neither makes two things the same.
    #[test]
    fn an_item_is_never_matched_with_something_unrelated() {
        let (_dir, mut repo) = library();
        let christmas = item(&mut repo, &pictures("Christmas", 1..4));
        let sun = item(&mut repo, &media(9, "Sun"));
        let saved = repo.take_over(&[add(christmas), add(sun)]).unwrap();
        repo.save_song(None, song("Welcome", &["words"])).unwrap();
        repo.save_song(None, song("!!!", &["other words"])).unwrap();
        for unrelated in [
            pictures("Easter", 20..22),
            media(10, "Moon"),
            // One is a song, the other a presentation.
            pictures("Welcome", 30..32),
            media(11, "Welcome"),
            song("Christmas", &["words"]),
            song("...", &["words"]),
        ] {
            let item = item(&mut repo, &unrelated);
            let title = unrelated.title;
            assert_eq!(resources(&repo, &[item]), [(item, None, false)], "{title}");
        }
        // The same presentation with one more picture is found by its title.
        let longer = item(&mut repo, &pictures("Christmas", 1..5));
        let checked = repo.check_schedule(&[longer]).unwrap();
        let resource = checked[0].resource.as_ref().unwrap();
        assert_eq!((resource.version, checked[0].related), (saved[0], false));
    }

    #[test]
    fn a_title_and_equal_words_do_not_make_two_songs_related() {
        let (_dir, mut repo) = library();
        let first = song("New Presentation", &["Week 1", "Offering"]);
        let first = repo.save_song(None, first).unwrap();
        let related = |repo: &mut Repository, slides: &[&str]| {
            let item = item(repo, &song("New Presentation", slides));
            let checked = repo.check_schedule(&[item]).unwrap().remove(0);
            (checked.resource.map(|r| r.version), checked.related)
        };
        assert_eq!(related(&mut repo, &["Week 2"]), (Some(first), false));
        // Every week has the same offering, and most of the other slides too.
        let shares = related(&mut repo, &["week 1", "OFFERING!", "Week 2"]);
        assert_eq!(shares, (Some(first), false));
        let mut own = repo.song(first).unwrap();
        own.sections[0].lyrics = "Week 2".into();
        let own = item(&mut repo, &own);
        assert!(repo.check_schedule(&[own]).unwrap()[0].related, "a copy");
        // Of two with that title, the one with more of its slides.
        let second = song("New Presentation", &["Week 2", "Offering"]);
        let second = repo.save_song(None, second).unwrap();
        let nearer = related(&mut repo, &["Week 2", "offering", "New"]);
        assert_eq!(nearer, (Some(second), false));
        assert_eq!(related(&mut repo, &["Offering"]), (None, false));
    }

    /// A copy that was added under another name has the same slides.
    #[test]
    fn an_edited_item_goes_to_the_song_with_its_title() {
        for _ in 0..8 {
            let (_dir, mut repo) = library();
            let grace = song("Grace", &["one", "two", "three"]);
            let original = repo.save_song(None, grace.clone()).unwrap();
            let mut easter = grace.clone();
            easter.title = "Grace (Easter)".into();
            easter.sections[2].lyrics = "Hallelujah".into();
            let easter = item(&mut repo, &easter);
            repo.take_over(&[add(easter)]).unwrap();
            let mut sunday = grace;
            sunday.sections[0].lyrics = "ONE!".into();
            sunday.sections[1].lyrics = "new".into();
            let sunday = item(&mut repo, &sunday);
            let found = resources(&repo, &[sunday]);
            assert_eq!(found, [(sunday, Some(original), false)]);
        }
    }

    /// The original lost slides, so the copy under another name has more of the
    /// item's.
    #[test]
    fn a_title_counts_before_the_number_of_shared_slides() {
        let (_dir, mut repo) = library();
        let grace = song("Grace", &["one", "two", "three"]);
        let original = repo.save_song(None, grace.clone()).unwrap();
        let mut easter = grace.clone();
        easter.title = "Grace (Easter)".into();
        let easter = item(&mut repo, &easter);
        repo.take_over(&[add(easter)]).unwrap();
        let mut shorter = grace.clone();
        shorter.sections.truncate(1);
        let original = repo.save_song(Some(original), shorter).unwrap();
        let mut sunday = grace;
        sunday.sections[2].lyrics = "new".into();
        let sunday = item(&mut repo, &sunday);
        let found = resources(&repo, &[sunday]);
        assert_eq!(found, [(sunday, Some(original), false)]);
    }

    #[test]
    fn an_edited_copy_is_found_when_it_became_the_other_kind() {
        let (_dir, mut repo) = library();
        let mut slides = song("Sermon", &["", "", ""]);
        for (n, section) in slides.sections.iter_mut().enumerate() {
            let image = crate::background::ImageRef {
                name: format!("{n}.png"),
                sha256: [n as u8; 32],
            };
            section.background = Some(Background::image(image));
        }
        let hidden = item(&mut repo, &slides);
        let saved = repo.take_over(&[add(hidden)]).unwrap()[0];
        assert_eq!(repo.presentations().unwrap().len(), 1);
        slides.sections[1].lyrics = "Job 38".into();
        assert!(!deck::is_deck(&slides));
        let edited = item(&mut repo, &slides);
        let checked = repo.check_schedule(&[edited]).unwrap().remove(0);
        assert_eq!(checked.resource.map(|r| r.version), Some(saved));
        assert!(checked.related);
        // It stays where the operator looks for it.
        let replace = TakeOver {
            replace: Some(saved),
            ..add(edited)
        };
        let now = repo.take_over(&[replace]).unwrap()[0];
        assert_eq!(repo.presentations().unwrap()[0].0, now);
    }

    /// Its words are in text boxes, which are no look to take from the library.
    #[test]
    fn a_presentation_with_words_stays_one_and_keeps_them() {
        use crate::element::{Elements, Role, SlideKind};
        let notices = |words: &[&str]| {
            let mut song = song("Notices", &vec![""; words.len()]);
            for (section, words) in song.sections.iter_mut().zip(words) {
                section.elements = Elements::of_kind(SlideKind::Content);
                section.elements.holding_mut(Role::Content).unwrap().words = (*words).into();
            }
            song
        };
        let (_dir, mut repo) = library();
        // A song of that name is not what it is compared with.
        repo.save_song(None, song("Notices", &["Choir"])).unwrap();
        let first = repo
            .save_presentation(notices(&["Choir", "Lunch"]))
            .unwrap();
        let second = repo.save_presentation(notices(&["Youth", "Camp"])).unwrap();
        let changed = item(&mut repo, &notices(&["youth!", "Camp", "Offering"]));
        assert_eq!(
            resources(&repo, &[changed]),
            [(changed, Some(second), false)]
        );
        let replace = TakeOver {
            version: changed,
            replace: Some(second),
            only_lyrics: true,
        };
        let now = repo.take_over(&[replace]).unwrap()[0];
        assert_eq!(repo.song(now).unwrap().sections[2].said(), "Offering");
        let new = item(&mut repo, &notices(&["Easter"]));
        let added = repo.take_over(&[add(new)]).unwrap()[0];
        let listed = repo.presentations().unwrap();
        assert_eq!(listed.len(), 3);
        assert!(
            [first, now, added]
                .iter()
                .all(|v| listed.iter().any(|l| l.0 == *v))
        );
    }

    /// "New Presentation" is what each one is called at first.
    #[test]
    fn an_item_the_library_has_is_found_among_many_of_its_title() {
        let (_dir, mut repo) = library();
        let decks: Vec<Version> = (0..40)
            .map(|n| item(&mut repo, &pictures("New Presentation", n..n + 2)))
            .collect();
        for deck in &decks {
            repo.take_over(&[add(*deck)]).unwrap();
        }
        assert!(resources(&repo, &decks[..32]).is_empty());
    }

    #[test]
    fn two_items_that_are_the_same_know_of_each_other() {
        let (_dir, mut repo) = library();
        let words = song("Unknown", &["a", "b"]);
        let one = item(&mut repo, &words);
        let source = Version {
            id: Id([8; 16]),
            revision: 3,
        };
        let same = repo.import_hidden(source, &words).unwrap();
        let other = item(&mut repo, &song("Unknown", &["a", "c"]));
        let checked = repo.check_schedule(&[one, same, other]).unwrap();
        let twins: Vec<_> = checked.iter().map(|c| c.twin).collect();
        assert_eq!(twins, [None, Some(one), None]);
    }

    #[test]
    fn only_lyrics_keep_pictures_and_the_look_of_each_slide() {
        let (_dir, mut repo) = library();
        let color = |n: u8| Some(Background::color([n, 0, 0]));
        let mut hymn = song("Hymn", &["one", "two", "three"]);
        for (n, section) in hymn.sections.iter_mut().enumerate() {
            section.background = color(n as u8 + 1);
        }
        hymn.sections[0].elements = crate::element::tests::rich();
        hymn.sections[2].label = "Chorus".into();
        let only = |id: u8, name: &str, sections: &[SectionId]| Variant {
            id: VariantId(Id([id; 16])),
            name: name.into(),
            occurrences: sections
                .iter()
                .zip(1..)
                .map(|(section, n)| Occurrence {
                    id: OccurrenceId(Id([n * 16 + id; 16])),
                    section: *section,
                })
                .collect(),
        };
        let [one, two, three] = [0, 1, 2].map(|at: usize| hymn.sections[at].id);
        hymn.variants = vec![only(1, "Short", &[one, three]), only(2, "Long", &[two])];
        let head = repo.save_song(None, hymn).unwrap();
        // From another computer: one slide more in front, the second one gone,
        // other words under the same label, and a picture.
        let mut foreign = song("Hymn", &["intro", "One", "", "drei"]);
        foreign.sections[2] = media(3, "Offering").sections.remove(0);
        foreign.sections[2].id = SectionId::allocate();
        foreign.sections[3].label = "chorus".into();
        let picture = foreign.sections[2].background.clone();
        let version = item(&mut repo, &foreign);
        let take = |replace| TakeOver {
            replace: Some(replace),
            only_lyrics: true,
            ..add(version)
        };
        let saved = repo.take_over(&[take(head)]).unwrap()[0];
        let stored = repo.song(saved).unwrap();
        let boxes = stored.sections.iter().map(|s| s.elements.list.len());
        assert_eq!(boxes.collect::<Vec<_>>(), [0, 3, 0, 0]);
        let slides = stored.sections.iter();
        let slides: Vec<_> = slides.map(|s| (&*s.lyrics, &s.background)).collect();
        assert_eq!(
            slides,
            [
                ("intro", &None),
                ("One", &color(1)),
                ("", &picture),
                ("drei", &color(3))
            ]
        );
        let names: Vec<_> = stored.variants.iter().map(|v| &*v.name).collect();
        assert_eq!(names, ["Short"], "the other one has lost its slide");

        // Its own arrangements come along, whatever its slides are called now.
        foreign.variants = vec![only(5, "Sunday", &[foreign.sections[1].id])];
        let version = item(&mut repo, &foreign);
        let take = TakeOver {
            version,
            ..take(saved)
        };
        let saved = repo.take_over(&[take]).unwrap()[0];
        let stored = repo.song(saved).unwrap();
        assert_eq!(stored.variants.len(), 1);
        assert_eq!(stored.variants[0].occurrences[0].section, one);
    }
}
