//! Collections in the library: of songs (schema 10, M1-04), of images and
//! videos (schema 13, M2-06). Every write returns
//! the whole new list, so the caller never shows a half-applied state.
use super::*;
use crate::collections::{
    Collection, Field, Kind, MAX_COLLECTIONS, MAX_RULES, Matcher, Matching, MediaTypes, Rule,
    Shelf, SongText, Test, under,
};
use rusqlite::Transaction;
use std::collections::HashSet;

// `matching`: 0 the songs in `collection_songs`, 1 all rules, 2 any rule.
// `field` and `test` are places in `Field::ALL` and `Test::ALL`. A deleted
// song keeps its rows, like its revisions; reads skip it.
pub(super) const SCHEMA10: &str = "CREATE TABLE collections(id BLOB PRIMARY KEY CHECK(length(id)=16), parent BLOB REFERENCES collections(id) ON DELETE CASCADE, folder INTEGER NOT NULL CHECK(folder IN (0,1)), name TEXT NOT NULL CHECK(length(CAST(name AS BLOB))<=1024), matching INTEGER NOT NULL DEFAULT 0 CHECK(matching IN (0,1,2)));
CREATE INDEX collections_parent ON collections(parent);
CREATE TABLE collection_rules(collection BLOB NOT NULL REFERENCES collections(id) ON DELETE CASCADE, position INTEGER NOT NULL, field INTEGER NOT NULL, test INTEGER NOT NULL, text TEXT NOT NULL CHECK(length(CAST(text AS BLOB))<=1024), PRIMARY KEY(collection,position));
CREATE TABLE collection_songs(collection BLOB NOT NULL REFERENCES collections(id) ON DELETE CASCADE, song BLOB NOT NULL REFERENCES songs(id), PRIMARY KEY(collection,song)) WITHOUT ROWID;
CREATE INDEX collection_songs_song ON collection_songs(song);
PRAGMA user_version=10;";

// `shelf` and `types` are places in `Shelf::ALL` and `MediaTypes::ALL`. Files
// have no row of their own in the library, so they are kept by name; one that
// is not in the profile's folder is not shown.
pub(super) const SCHEMA13: &str = "ALTER TABLE collections ADD COLUMN shelf INTEGER NOT NULL DEFAULT 0;
ALTER TABLE collections ADD COLUMN types INTEGER NOT NULL DEFAULT 0;
CREATE TABLE collection_media(collection BLOB NOT NULL REFERENCES collections(id) ON DELETE CASCADE, video INTEGER NOT NULL CHECK(video IN (0,1)), name TEXT NOT NULL CHECK(length(CAST(name AS BLOB))<=1024), PRIMARY KEY(collection,video,name)) WITHOUT ROWID;
PRAGMA user_version=13;";

pub(super) fn at<T: Copy>(all: &[T], place: i64) -> Result<T> {
    usize::try_from(place)
        .ok()
        .and_then(|place| all.get(place))
        .copied()
        .ok_or(Error::Corrupt)
}

fn rules_of(db: &Connection, id: Id) -> Result<Vec<Rule>> {
    let mut statement = db.prepare_cached(
        "SELECT field,test,text FROM collection_rules WHERE collection=? ORDER BY position LIMIT ?",
    )?;
    let mut rows = statement.query(params![&id.0[..], MAX_RULES as i64 + 1])?;
    let mut rules = Vec::new();
    while let Some(row) = rows.next()? {
        rules.push(Rule {
            field: at(&Field::ALL, row.get(0)?)?,
            test: at(&Test::ALL, row.get(1)?)?,
            text: row.get(2)?,
        });
    }
    Ok(rules)
}

impl Repository {
    /// Every folder and collection, in no particular order.
    pub fn collections(&self) -> Result<Vec<Collection>> {
        let mut statement = self.db.prepare_cached(
            "SELECT id,parent,folder,name,matching,shelf,types FROM collections LIMIT ?",
        )?;
        let mut rows = statement.query(params![MAX_COLLECTIONS as i64 + 1])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            let id = read_id(row.get(0)?)?;
            let kind = if row.get(2)? {
                Kind::Folder
            } else {
                Kind::Items {
                    matching: at(
                        &[None, Some(Matching::All), Some(Matching::Any)],
                        row.get(4)?,
                    )?,
                    rules: rules_of(&self.db, id)?,
                    types: at(&MediaTypes::ALL, row.get(6)?)?,
                }
            };
            let collection = Collection {
                id,
                shelf: at(&Shelf::ALL, row.get(5)?)?,
                parent: row.get::<_, Option<_>>(1)?.map(read_id).transpose()?,
                name: row.get(3)?,
                kind,
            };
            if !collection.is_valid() {
                return Err(Error::Corrupt);
            }
            list.push(collection);
        }
        if list.len() > MAX_COLLECTIONS {
            return Err(Error::Corrupt);
        }
        Ok(list)
    }

    /// Creates or changes a folder or collection. Its parent must be a folder
    /// of the same tab outside it. A folder stays a folder, and in its tab.
    pub fn save_collection(&mut self, collection: &Collection) -> Result<Vec<Collection>> {
        if !collection.is_valid() {
            return Err(Error::Invalid);
        }
        let list = self.collections()?;
        let old = list.iter().find(|c| c.id == collection.id);
        if old.is_some_and(|old| {
            old.is_folder() != collection.is_folder() || old.shelf != collection.shelf
        }) {
            return Err(Error::Invalid);
        }
        if let Some(parent) = collection.parent {
            let folder = list.iter().find(|c| c.id == parent).ok_or(Error::Missing)?;
            if !folder.is_folder()
                || folder.shelf != collection.shelf
                || under(&list, collection.id).contains(&parent)
            {
                return Err(Error::Invalid);
            }
        }
        if old.is_none() && list.len() >= MAX_COLLECTIONS {
            return Err(Error::Budget);
        }
        let (matching, rules, types) = match &collection.kind {
            Kind::Folder => (0, &[][..], MediaTypes::All),
            Kind::Items {
                matching,
                rules,
                types,
            } => (
                match matching {
                    None => 0,
                    Some(Matching::All) => 1,
                    Some(Matching::Any) => 2,
                },
                &rules[..],
                *types,
            ),
        };
        let id = &collection.id.0[..];
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        // Not INSERT OR REPLACE: that deletes the row and, with it, its songs.
        tx.execute(
            "INSERT INTO collections(id,parent,folder,name,matching,shelf,types) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET parent=?2,name=?4,matching=?5,types=?7",
            params![
                id,
                collection.parent.map(|p| p.0.to_vec()),
                collection.is_folder(),
                collection.name.trim(),
                matching,
                collection.shelf as i64,
                types as i64
            ],
        )?;
        tx.execute("DELETE FROM collection_rules WHERE collection=?", [id])?;
        for (position, rule) in rules.iter().enumerate() {
            tx.execute(
                "INSERT INTO collection_rules VALUES(?,?,?,?,?)",
                params![
                    id,
                    position as i64,
                    rule.field as i64,
                    rule.test as i64,
                    rule.text
                ],
            )?;
        }
        tx.commit()?;
        self.collections()
    }

    /// Deletes a collection, or a folder with all its collections. Songs stay
    /// in the library, and files in the profile.
    pub fn delete_collection(&mut self, id: Id) -> Result<Vec<Collection>> {
        if self
            .db
            .execute("DELETE FROM collections WHERE id=?", [&id.0[..]])?
            != 1
        {
            return Err(Error::Missing);
        }
        self.collections()
    }

    /// Puts songs into a collection without rules (`put`) or takes them out.
    /// A song already there, or no longer in the library, changes nothing.
    pub fn change_collection_songs(&mut self, id: Id, songs: &[Id], put: bool) -> Result<()> {
        if songs.len() > MAX_COLLECTION_BATCH {
            return Err(Error::Invalid);
        }
        let tx = self.change_picked(id, Shelf::Songs)?;
        {
            let mut change = tx.prepare(if put {
                "INSERT OR IGNORE INTO collection_songs SELECT ?1,id FROM songs WHERE id=?2 AND deleted=0 AND kind=0"
            } else {
                "DELETE FROM collection_songs WHERE collection=?1 AND song=?2"
            })?;
            for song in songs {
                change.execute(params![&id.0[..], &song.0[..]])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// A change to what was put into a collection without rules.
    fn change_picked(&mut self, id: Id, shelf: Shelf) -> Result<Transaction<'_>> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let picked: Option<bool> = tx
            .query_row(
                "SELECT folder=0 AND matching=0 AND shelf=?2 FROM collections WHERE id=?1",
                params![&id.0[..], shelf as i64],
                |r| r.get(0),
            )
            .optional()?;
        if !picked.ok_or(Error::Missing)? {
            return Err(Error::Invalid);
        }
        Ok(tx)
    }

    /// Puts a file into a media collection without rules (`put`) or takes it
    /// out. One that is already there changes nothing.
    pub fn change_collection_media(&mut self, id: Id, file: &MediaFile, put: bool) -> Result<()> {
        let tx = self.change_picked(id, Shelf::Media)?;
        let video = matches!(file, MediaFile::Video(_));
        tx.execute(
            if put {
                "INSERT OR IGNORE INTO collection_media VALUES(?,?,?)"
            } else {
                "DELETE FROM collection_media WHERE collection=? AND video=? AND name=?"
            },
            params![&id.0[..], video, file.name()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The files put into a media collection, or into any without rules under
    /// a folder. `collections::MediaFilter` adds what rules find.
    pub fn collection_media(&self, id: Id) -> Result<HashSet<MediaFile>> {
        let list = self.collections()?;
        if !list.iter().any(|c| c.id == id) {
            return Err(Error::Missing);
        }
        let under = under(&list, id);
        let mut files = HashSet::new();
        for collection in list
            .iter()
            .filter(|c| c.is_picked() && under.contains(&c.id))
        {
            let mut statement = self
                .db
                .prepare_cached("SELECT video,name FROM collection_media WHERE collection=?")?;
            let mut rows = statement.query([&collection.id.0[..]])?;
            while let Some(row) = rows.next()? {
                let name = row.get(1)?;
                files.insert(if row.get(0)? {
                    MediaFile::Video(name)
                } else {
                    MediaFile::Image(name)
                });
            }
        }
        Ok(files)
    }

    /// The current songs of a collection, or of every collection under a
    /// folder. Rules read the search index, so no song payload is decoded.
    pub fn collection_songs(&self, id: Id) -> Result<HashSet<Id>> {
        let list = self.collections()?;
        if !list.iter().any(|c| c.id == id) {
            return Err(Error::Missing);
        }
        let under = under(&list, id);
        let mut songs = HashSet::new();
        let mut matchers = Vec::new();
        for collection in list.iter().filter(|c| under.contains(&c.id)) {
            match &collection.kind {
                Kind::Folder => {}
                Kind::Items {
                    matching: Some(matching),
                    rules,
                    ..
                } => matchers.extend(Matcher::new(*matching, rules)),
                Kind::Items { matching: None, .. } => {
                    let mut statement = self.db.prepare_cached("SELECT c.song FROM collection_songs c JOIN songs s ON s.id=c.song WHERE c.collection=? AND s.deleted=0 AND s.kind=0")?;
                    let mut rows = statement.query([&collection.id.0[..]])?;
                    while let Some(row) = rows.next()? {
                        songs.insert(read_id(row.get(0)?)?);
                    }
                }
            }
        }
        if matchers.is_empty() {
            return Ok(songs);
        }
        let words = if matchers.iter().any(Matcher::reads_words) {
            "f.lyrics"
        } else {
            "''"
        };
        let mut statement = self.db.prepare_cached(&format!("SELECT m.song,f.title,m.author,m.copyright,m.administrator,{words} FROM search_rows m JOIN songs s ON s.id=m.song JOIN song_search f ON f.rowid=m.row WHERE s.deleted=0 AND s.kind=0"))?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let text = |column| row.get_ref(column)?.as_str().map_err(|_| Error::Corrupt);
            let song = SongText {
                title: text(1)?,
                author: text(2)?,
                copyright: text(3)?,
                administrator: text(4)?,
                words: text(5)?,
            };
            if matchers.iter().any(|m| m.matches(song)) {
                songs.insert(read_id(row.get(0)?)?);
            }
        }
        Ok(songs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> (tempfile::TempDir, PathBuf, Repository) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let repo = Repository::open(&path).unwrap();
        (dir, path, repo)
    }

    fn song(title: &str, author: &str, words: &str) -> Song {
        Song {
            masters: Default::default(),
            title: title.into(),
            authors: author.into(),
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
                format: SlideFormat::default(),
                background: None,
            }],
            master: None,
            looping: false,
        }
    }

    fn folder(id: u8, parent: Option<u8>, name: &str) -> Collection {
        Collection {
            id: Id([id; 16]),
            shelf: Shelf::Songs,
            parent: parent.map(|p| Id([p; 16])),
            name: name.into(),
            kind: Kind::Folder,
        }
    }

    fn picked(id: u8, parent: Option<u8>, name: &str) -> Collection {
        Collection {
            kind: Kind::Items {
                matching: None,
                rules: Vec::new(),
                types: MediaTypes::All,
            },
            ..folder(id, parent, name)
        }
    }

    fn ruled(id: u8, parent: Option<u8>, name: &str, text: &str) -> Collection {
        Collection {
            kind: Kind::Items {
                matching: Some(Matching::All),
                rules: vec![Rule {
                    field: Field::Words,
                    test: Test::Contains,
                    text: text.into(),
                }],
                types: MediaTypes::All,
            },
            ..folder(id, parent, name)
        }
    }

    fn set(versions: &[Version]) -> HashSet<Id> {
        versions.iter().map(|v| v.id).collect()
    }

    #[test]
    fn a_folder_shows_the_songs_of_every_collection_under_it() {
        let (_dir, path, mut repo) = library();
        let star = repo.save_song(None, song("Star", "", "a star")).unwrap();
        let tomb = repo.save_song(None, song("Tomb", "", "a tomb")).unwrap();
        let other = repo.save_song(None, song("Other", "", "a door")).unwrap();
        repo.save_collection(&folder(1, None, "Holiday")).unwrap();
        repo.save_collection(&folder(2, Some(1), "Easter")).unwrap();
        repo.save_collection(&ruled(3, Some(2), "Tombs", "tomb"))
            .unwrap();
        repo.save_collection(&picked(4, Some(1), "Christmas"))
            .unwrap();
        repo.save_collection(&picked(5, None, "Doors")).unwrap();
        let id = |n: u8| Id([n; 16]);
        repo.change_collection_songs(id(4), &[star.id, star.id], true)
            .unwrap();
        repo.change_collection_songs(id(5), &[other.id], true)
            .unwrap();
        // Kept over a restart.
        drop(repo);
        let mut repo = Repository::open(&path).unwrap();
        assert_eq!(repo.collections().unwrap().len(), 5);
        assert_eq!(repo.collection_songs(id(3)).unwrap(), set(&[tomb]));
        assert_eq!(repo.collection_songs(id(4)).unwrap(), set(&[star]));
        assert_eq!(repo.collection_songs(id(1)).unwrap(), set(&[star, tomb]));
        // Deleting the folder deletes what is under it, and no song.
        let left = repo.delete_collection(id(1)).unwrap();
        assert_eq!(left, [picked(5, None, "Doors")]);
        assert_eq!(repo.collection_songs(id(3)), Err(Error::Missing));
        assert_eq!(repo.library(SongOrder::default()).unwrap().len(), 3);
        for table in ["collection_rules", "collection_songs"] {
            let rows: i64 = repo
                .db
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(rows, i64::from(table == "collection_songs"), "{table}");
        }
    }

    #[test]
    fn editing_keeps_the_songs_and_rules_follow_the_library() {
        let (_dir, _path, mut repo) = library();
        let first = repo.save_song(None, song("One", "", "river")).unwrap();
        let second = repo.save_song(None, song("Two", "", "river")).unwrap();
        repo.save_collection(&picked(1, None, "Water")).unwrap();
        let id = Id([1; 16]);
        repo.change_collection_songs(id, &[first.id], true).unwrap();
        // Rules on: what they find, not what was put in, and no more putting.
        let list = repo
            .save_collection(&ruled(1, None, " Rivers ", "river"))
            .unwrap();
        assert_eq!(list, [ruled(1, None, "Rivers", "river")]);
        assert_eq!(repo.collection_songs(id).unwrap(), set(&[first, second]));
        assert_eq!(
            repo.change_collection_songs(id, &[second.id], true),
            Err(Error::Invalid)
        );
        let first = repo
            .save_song(Some(first), song("One", "", "mountain"))
            .unwrap();
        assert_eq!(repo.collection_songs(id).unwrap(), set(&[second]));
        repo.delete_song(second).unwrap();
        assert!(repo.collection_songs(id).unwrap().is_empty());
        // Rules off: the song that was put in is back, at its new revision.
        repo.save_collection(&picked(1, None, "Water")).unwrap();
        assert_eq!(repo.collection_songs(id).unwrap(), set(&[first]));
        repo.change_collection_songs(id, &[first.id], false)
            .unwrap();
        assert!(repo.collection_songs(id).unwrap().is_empty());
    }

    #[test]
    fn songs_and_folders_go_only_where_they_belong() {
        let (_dir, _path, mut repo) = library();
        let kept = repo.save_song(None, song("Kept", "", "x")).unwrap();
        let gone = repo.save_song(None, song("Gone", "", "x")).unwrap();
        let slides = repo.save_presentation(song("Slides", "", "x")).unwrap();
        repo.delete_song(gone).unwrap();
        repo.save_collection(&folder(1, None, "Outer")).unwrap();
        repo.save_collection(&folder(2, Some(1), "Inner")).unwrap();
        repo.save_collection(&picked(3, None, "Songs")).unwrap();
        let before = repo.collections().unwrap();
        for (wrong, error) in [
            (folder(1, Some(2), "Outer"), Error::Invalid),
            (folder(1, Some(1), "Outer"), Error::Invalid),
            (picked(4, Some(3), "In a collection"), Error::Invalid),
            (picked(4, Some(9), "In nothing"), Error::Missing),
            (picked(1, None, "No longer a folder"), Error::Invalid),
            (picked(4, None, "  "), Error::Invalid),
        ] {
            assert_eq!(repo.save_collection(&wrong), Err(error), "{wrong:?}");
        }
        let id = |n: u8| Id([n; 16]);
        for (to, error) in [(1, Error::Invalid), (9, Error::Missing)] {
            assert_eq!(
                repo.change_collection_songs(id(to), &[kept.id], true),
                Err(error)
            );
        }
        assert_eq!(repo.collections().unwrap(), before);
        repo.change_collection_songs(id(3), &[gone.id, slides.id, kept.id], true)
            .unwrap();
        assert_eq!(repo.collection_songs(id(3)).unwrap(), set(&[kept]));
    }

    #[test]
    fn media_collections_keep_files_by_kind_and_name_apart_from_songs() {
        let (_dir, path, mut repo) = library();
        let star = repo.save_song(None, song("Star", "", "x")).unwrap();
        let media = |collection: Collection| Collection {
            shelf: Shelf::Media,
            ..collection
        };
        let ruled = Collection {
            kind: Kind::Items {
                matching: Some(Matching::Any),
                rules: vec![Rule {
                    field: Field::FileName,
                    test: Test::Is,
                    text: "a.png".into(),
                }],
                types: MediaTypes::Videos,
            },
            ..media(folder(4, Some(1), "Rules"))
        };
        for collection in [
            media(folder(1, None, "Backgrounds")),
            media(picked(2, Some(1), "Crosses")),
            media(picked(3, None, "Elsewhere")),
            ruled.clone(),
            picked(5, None, "Songs"),
        ] {
            repo.save_collection(&collection).unwrap();
        }
        let id = |n: u8| Id([n; 16]);
        // The same name as an image and as a video are two files.
        let image = MediaFile::Image("Cross.png".into());
        let video = MediaFile::Video("Cross.png".into());
        repo.change_collection_media(id(2), &image, true).unwrap();
        repo.change_collection_media(id(2), &image, true).unwrap();
        repo.change_collection_media(id(3), &video, true).unwrap();
        for (to, error) in [
            (1, Error::Invalid),
            (4, Error::Invalid),
            (5, Error::Invalid),
            (9, Error::Missing),
        ] {
            assert_eq!(
                repo.change_collection_media(id(to), &image, true),
                Err(error)
            );
        }
        assert_eq!(
            repo.change_collection_songs(id(2), &[star.id], true),
            Err(Error::Invalid)
        );
        // A tree never crosses from one tab into the other.
        for wrong in [
            picked(6, Some(1), "Songs in a media folder"),
            Collection {
                parent: None,
                ..picked(2, None, "Now songs")
            },
        ] {
            assert_eq!(repo.save_collection(&wrong), Err(Error::Invalid));
        }
        drop(repo);
        let mut repo = Repository::open(&path).unwrap();
        assert!(repo.collections().unwrap().contains(&ruled));
        let one = HashSet::from([image.clone()]);
        assert_eq!(repo.collection_media(id(1)).unwrap(), one);
        assert_eq!(
            repo.collection_media(id(3)).unwrap(),
            HashSet::from([video])
        );
        repo.change_collection_media(id(2), &image, false).unwrap();
        assert!(repo.collection_media(id(1)).unwrap().is_empty());
        repo.delete_collection(id(1)).unwrap();
        assert_eq!(repo.collections().unwrap().len(), 2);
    }

    #[test]
    fn a_search_in_a_collection_finds_its_songs_behind_many_others() {
        let (_dir, _path, mut repo) = library();
        // More better hits outside the collection than one search returns.
        for n in 0..search::MAX_HITS + 5 {
            repo.save_song(None, song(&format!("River {n:03}"), "", "x"))
                .unwrap();
        }
        let inside = repo
            .save_song(None, song("Zebra", "", "by the river"))
            .unwrap();
        let everywhere = repo.search("river", 1).unwrap();
        assert!(everywhere.truncated);
        assert!(everywhere.hits.iter().all(|h| h.version != inside));
        let among = HashSet::from([inside.id]);
        let found = repo.search_among("river", 2, Some(&among)).unwrap();
        assert!(!found.truncated);
        assert_eq!(
            found.hits.iter().map(|h| h.version).collect::<Vec<_>>(),
            [inside]
        );
    }

    /// A schema 9 library: a current one without the collection tables.
    fn schema9(path: &std::path::Path) -> Version {
        let mut repo = Repository::open(path).unwrap();
        let v = repo.save_song(None, song("Nine", "", "x")).unwrap();
        drop(repo);
        Connection::open(path)
            .unwrap()
            .execute_batch("DROP TABLE song_masters; DROP TABLE section_elements; DROP TABLE song_loops; DROP TABLE alert_templates; DROP TABLE alert_tokens; DROP TABLE media_files; DROP TABLE collection_media; DROP TABLE collection_songs; DROP TABLE collection_rules; DROP TABLE collections; PRAGMA user_version=9;")
            .unwrap();
        v
    }

    #[test]
    fn schema9_migration_adds_no_collections_behind_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let v = schema9(&path);
        let mut repo = Repository::open(&path).unwrap();
        assert_eq!(library_schema(&path), Ok(newest_schema()));
        assert!(repo.collections().unwrap().is_empty());
        repo.save_collection(&picked(1, None, "After")).unwrap();
        assert_eq!(repo.song(v).unwrap().title, "Nine");
        let backup = dir.path().join("library.schema9-backup");
        assert_eq!(library_schema(&backup), Ok(9));
        let old = Repository::open_internal(&backup, false).unwrap();
        assert_eq!(old.song(v).unwrap().title, "Nine");
    }

    #[test]
    fn schema9_migration_abort_keeps_schema9_and_the_verified_backup() {
        const CHILD: &str = "SELA_ABORT_MIGRATION_SCHEMA10";
        if let Some(path) = std::env::var_os(CHILD) {
            let _ = Repository::open(std::path::Path::new(&path));
            panic!("schema 10 abort hook did not run");
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema9(&path);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::collections::tests::schema9_migration_abort_keeps_schema9_and_the_verified_backup",
            ])
            .env(CHILD, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(library_schema(&path), Ok(9));
        assert_eq!(
            library_schema(&dir.path().join("library.schema9-backup")),
            Ok(9)
        );
    }

    /// A schema 12 library with a song collection: a current one without what
    /// media collections added.
    fn schema12(path: &std::path::Path) -> Version {
        let mut repo = Repository::open(path).unwrap();
        let v = repo.save_song(None, song("Twelve", "", "x")).unwrap();
        repo.save_collection(&picked(1, None, "Kept")).unwrap();
        repo.change_collection_songs(Id([1; 16]), &[v.id], true)
            .unwrap();
        drop(repo);
        Connection::open(path)
            .unwrap()
            .execute_batch("DROP TABLE song_masters; DROP TABLE section_elements; DROP TABLE song_loops; DROP TABLE media_files; DROP TABLE collection_media; ALTER TABLE collections DROP COLUMN shelf; ALTER TABLE collections DROP COLUMN types; PRAGMA user_version=12;")
            .unwrap();
        v
    }

    #[test]
    fn schema12_migration_keeps_song_collections_behind_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let v = schema12(&path);
        let repo = Repository::open(&path).unwrap();
        assert_eq!(library_schema(&path), Ok(newest_schema()));
        assert_eq!(repo.collections().unwrap(), [picked(1, None, "Kept")]);
        assert_eq!(repo.collection_songs(Id([1; 16])).unwrap(), set(&[v]));
        let backup = dir.path().join("library.schema12-backup");
        assert_eq!(library_schema(&backup), Ok(12));
    }

    #[test]
    fn schema12_migration_abort_keeps_schema12_and_the_verified_backup() {
        const CHILD: &str = "SELA_ABORT_MIGRATION_SCHEMA13";
        if let Some(path) = std::env::var_os(CHILD) {
            let _ = Repository::open(std::path::Path::new(&path));
            panic!("schema 13 abort hook did not run");
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema12(&path);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::collections::tests::schema12_migration_abort_keeps_schema12_and_the_verified_backup",
            ])
            .env(CHILD, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(library_schema(&path), Ok(12));
        assert_eq!(
            library_schema(&dir.path().join("library.schema12-backup")),
            Ok(12)
        );
    }

    /// `SELA_COLLECTION_BENCH=1 cargo test --release collection_bench -- --nocapture`
    #[test]
    fn collection_bench_20k() {
        if std::env::var_os("SELA_COLLECTION_BENCH").is_none() {
            return;
        }
        let (_dir, _path, mut repo) = library();
        let words = "Shine on the water until the dawn comes home again\n".repeat(20);
        let songs: Vec<_> = (0..20_000)
            .map(|n| ImportWrite {
                replace: None,
                song: Arc::new(song(&format!("Song {n}"), "Writer", &words)),
            })
            .collect();
        for chunk in songs.chunks(MAX_IMPORT_SONGS) {
            repo.commit_import(chunk.to_vec(), &AtomicBool::new(false))
                .unwrap();
        }
        repo.save_collection(&ruled(1, None, "Rule", "dawn comes"))
            .unwrap();
        repo.save_collection(&picked(2, None, "Picked")).unwrap();
        let all: Vec<Id> = repo
            .library(SongOrder::default())
            .unwrap()
            .iter()
            .map(|(v, _)| v.id)
            .collect();
        let timed = |what: &str, start: std::time::Instant| {
            println!("{what}: {:?}", start.elapsed());
        };
        let start = std::time::Instant::now();
        repo.change_collection_songs(Id([2; 16]), &all, true)
            .unwrap();
        timed("put 20k songs", start);
        for (what, id) in [("rule over words", 1), ("picked", 2)] {
            let start = std::time::Instant::now();
            assert_eq!(repo.collection_songs(Id([id; 16])).unwrap().len(), 20_000);
            timed(what, start);
        }
        let among: HashSet<Id> = all.into_iter().collect();
        for (what, among) in [("search all", None), ("search among", Some(&among))] {
            let start = std::time::Instant::now();
            repo.search_among("da", 1, among).unwrap();
            timed(what, start);
        }
    }
}
