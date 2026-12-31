//! Images and videos of the profile (M2-06): the title and settings a file was
//! given, and which songs, presentations and themes show it, asked before it is
//! deleted.
use super::*;
use crate::background::{Aspect, Background, Fill};
use crate::playback::Clip;

/// Longest title of a file, in characters.
pub const MAX_MEDIA_TITLE_CHARS: usize = 200;

// `aspect` is a place in `ASPECTS`; NULL is Auto, as for `repeating`. Files have
// no row until something about them is changed.
pub(super) const SCHEMA14: &str = "CREATE TABLE media_files(video INTEGER NOT NULL CHECK(video IN (0,1)), name TEXT NOT NULL CHECK(length(CAST(name AS BLOB))<=1024), title TEXT NOT NULL CHECK(length(CAST(title AS BLOB))<=1024), repeating INTEGER CHECK(repeating IN (0,1)), aspect INTEGER, PRIMARY KEY(video,name)) WITHOUT ROWID;
PRAGMA user_version=14;";

// `Clip::to_bytes`; NULL is the whole video as loud as it is.
pub(super) const SCHEMA15: &str = "ALTER TABLE media_files ADD COLUMN clip BLOB;
PRAGMA user_version=15;";

const ASPECTS: [Aspect; 3] = [Aspect::Maintain, Aspect::Stretch, Aspect::Zoom];

/// A file of the profile's Images or Videos folder.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MediaFile {
    Image(String),
    Video(String),
}

impl MediaFile {
    pub fn name(&self) -> &str {
        let (Self::Image(name) | Self::Video(name)) = self;
        name
    }

    fn new(video: bool, name: String) -> Self {
        if video {
            Self::Video(name)
        } else {
            Self::Image(name)
        }
    }

    fn is_video(&self) -> bool {
        matches!(self, Self::Video(_))
    }

    /// Its name without the extension (EW8-OBS-039): its title until it gets
    /// one of its own.
    pub fn title(&self) -> &str {
        crate::videos::stem(self.name())
    }

    pub fn is_shown_by(&self, background: &Background) -> bool {
        match (self, &background.fill) {
            (Self::Image(name), Fill::Media(Some(image))) => image.name == *name,
            (Self::Video(name), Fill::Video { video, .. }) => video.name == *name,
            _ => false,
        }
    }
}

/// What the operator set for a file, used when it is shown as an item of its
/// own (EW8-OBS-103). The default is what a file has that nobody touched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaProperties {
    /// Empty: the name of the file.
    pub title: String,
    /// `None` is Auto, for a video. An image has no such setting.
    pub repeating: Option<bool>,
    /// `None` is Auto.
    pub aspect: Option<Aspect>,
    /// Of a video: what plays of it, and how loud.
    pub clip: Clip,
}

impl MediaProperties {
    /// What Sela calls the file.
    pub fn title_of<'a>(&'a self, file: &'a MediaFile) -> &'a str {
        if self.title.is_empty() {
            file.title()
        } else {
            &self.title
        }
    }

    /// One line within the limit, and only settings the file has.
    pub fn is_valid(&self, file: &MediaFile) -> bool {
        !self.title.contains(char::is_control)
            && self.title.trim() == self.title
            && self.title.chars().count() <= MAX_MEDIA_TITLE_CHARS
            && self.clip.is_valid()
            && (file.is_video() || (self.repeating.is_none() && self.clip == Clip::default()))
    }
}

/// The files that have a title or settings of their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaBook(HashMap<MediaFile, MediaProperties>);

impl MediaBook {
    pub fn get(&self, file: &MediaFile) -> MediaProperties {
        self.0.get(file).cloned().unwrap_or_default()
    }

    /// What Sela calls the file.
    pub fn title<'a>(&'a self, file: &'a MediaFile) -> &'a str {
        self.0.get(file).map_or(file.title(), |p| p.title_of(file))
    }
}

/// What turns black when a file is deleted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaUsers {
    /// Current songs and presentations by title, then themes by name.
    pub titles: Vec<String>,
    /// An item of the schedule that was asked about.
    pub scheduled: bool,
}

/// `many` is 1 for the elements of a slide and 2 for masters: these have several
/// fills.
const BACKGROUNDS: &str = "(SELECT song,revision,background,0 AS many FROM song_backgrounds UNION ALL SELECT song,revision,background,0 FROM section_backgrounds UNION ALL SELECT song,revision,elements,1 FROM section_elements UNION ALL SELECT song,revision,masters,2 FROM song_masters)";

impl Repository {
    /// The files that have a title or settings of their own.
    pub fn media_book(&self) -> Result<MediaBook> {
        let mut statement = self
            .db
            .prepare_cached("SELECT video,name,title,repeating,aspect,clip FROM media_files")?;
        let mut rows = statement.query([])?;
        let mut book = MediaBook::default();
        while let Some(row) = rows.next()? {
            let file = MediaFile::new(row.get(0)?, row.get(1)?);
            let aspect: Option<i64> = row.get(4)?;
            let properties = MediaProperties {
                title: row.get(2)?,
                repeating: row.get(3)?,
                aspect: aspect
                    .map(|place| collections::at(&ASPECTS, place))
                    .transpose()?,
                clip: match row.get::<_, Option<Vec<u8>>>(5)? {
                    None => Clip::default(),
                    Some(bytes) => Clip::from_bytes(&bytes).ok_or(Error::Corrupt)?,
                },
            };
            if !properties.is_valid(&file) {
                return Err(Error::Corrupt);
            }
            book.0.insert(file, properties);
        }
        Ok(book)
    }

    /// The default takes the file's row away.
    pub fn save_media(&mut self, file: &MediaFile, to: &MediaProperties) -> Result<MediaBook> {
        if !to.is_valid(file) {
            return Err(Error::Invalid);
        }
        if *to == MediaProperties::default() {
            self.db.execute(
                "DELETE FROM media_files WHERE video=? AND name=?",
                params![file.is_video(), file.name()],
            )?;
        } else {
            let aspect = to.aspect.and_then(|a| ASPECTS.iter().position(|&b| a == b));
            self.db.execute(
                "INSERT OR REPLACE INTO media_files VALUES(?,?,?,?,?,?)",
                params![
                    file.is_video(),
                    file.name(),
                    to.title,
                    to.repeating,
                    aspect.map(|place| place as i64),
                    (to.clip != Clip::default()).then(|| to.clip.to_bytes())
                ],
            )?;
        }
        self.media_book()
    }

    /// The file was deleted: a later one with its name starts afresh, with no
    /// title or settings and in no collection.
    pub fn forget_media(&mut self, file: &MediaFile) -> Result<MediaBook> {
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let key = params![file.is_video(), file.name()];
        tx.execute("DELETE FROM media_files WHERE video=? AND name=?", key)?;
        tx.execute("DELETE FROM collection_media WHERE video=? AND name=?", key)?;
        tx.commit()?;
        self.media_book()
    }

    /// What has this background now, on a slide or behind all of them.
    /// `schedule` is the open one: its items keep the revision they were
    /// added at.
    pub fn media_users(&self, media: &MediaFile, schedule: &[Version]) -> Result<MediaUsers> {
        // `instr` finds the few rows worth decoding.
        let mut statement = self.db.prepare(&format!(
            "SELECT s.id,f.title,b.background,b.many FROM songs s JOIN {BACKGROUNDS} b ON b.song=s.id AND b.revision=s.head JOIN search_rows m ON m.song=s.id JOIN song_search f ON f.rowid=m.row WHERE s.deleted=0 AND instr(b.background,?)>0 ORDER BY f.title COLLATE NOCASE,s.id"
        ))?;
        let mut rows = statement.query([media.name().as_bytes()])?;
        let mut users = MediaUsers::default();
        let mut last = None;
        while let Some(row) = rows.next()? {
            let id = read_id(row.get(0)?)?;
            if last != Some(id) && shown(media, row, 2)? {
                users.titles.push(row.get(1)?);
                last = Some(id);
            }
        }
        let shows = |theme: &Theme| theme.fills().any(|fill| media.is_shown_by(fill));
        let themes = self.themes()?.themes.into_iter().filter(shows);
        users.titles.extend(themes.map(|theme| theme.name));
        let mut statement = self.db.prepare(&format!(
            "SELECT background,many FROM {BACKGROUNDS} WHERE song=? AND revision=? AND instr(background,?)>0"
        ))?;
        for version in schedule {
            let item = params![&version.id.0[..], version.revision, media.name().as_bytes()];
            let mut rows = statement.query(item)?;
            while let Some(row) = rows.next()? {
                users.scheduled |= shown(media, row, 0)?;
            }
        }
        Ok(users)
    }
}

/// Whether the row of `BACKGROUNDS` that begins at `column` shows the file.
fn shown(media: &MediaFile, row: &rusqlite::Row<'_>, column: usize) -> Result<bool> {
    let encoded = row.get_ref(column)?.as_blob().map_err(|_| Error::Corrupt)?;
    Ok(match row.get(column + 1)? {
        0 => {
            let background = Background::decode(encoded).ok_or(Error::Corrupt)?;
            media.is_shown_by(&background)
        }
        1 => {
            let elements = Elements::decode(encoded).ok_or(Error::Corrupt)?;
            elements.fills().any(|fill| media.is_shown_by(fill))
        }
        _ => {
            let masters = Masters::decode(encoded).ok_or(Error::Corrupt)?;
            masters.fills().any(|fill| media.is_shown_by(fill))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        background::{VideoRef, tests::image},
        collections::{Collection, Kind, MediaTypes, Shelf},
        playback::Level,
    };

    fn song(title: &str, master: Option<Background>, slide: Option<Background>) -> Song {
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
                lyrics: "sun.png".into(),
                format: SlideFormat::default(),
                background: slide,
            }],
            master,
            looping: false,
        }
    }

    #[test]
    fn media_users_are_what_shows_the_file_now() {
        let dir = tempfile::tempdir().unwrap();
        let mut repo = Repository::open(&dir.path().join("library.sqlite")).unwrap();
        let sun = || Some(image("sun.png"));
        repo.save_song(None, song("Twice", sun(), sun())).unwrap();
        repo.save_presentation(song("Announcements", None, sun()))
            .unwrap();
        // The name in the words, a longer name, a video of the same name.
        repo.save_song(None, song("Words only", None, None))
            .unwrap();
        repo.save_song(None, song("Longer", Some(image("my sun.png")), None))
            .unwrap();
        let video = |name: &str| Background {
            fill: Fill::Video {
                video: VideoRef {
                    name: name.into(),
                    bytes: 1,
                    fingerprint: [1; 32],
                },
                repeat: true,
                clip: Clip::default(),
            },
            aspect: Aspect::Stretch,
        };
        repo.save_song(None, song("Moving", Some(video("sun.mp4")), None))
            .unwrap();
        // On a slide, beside a shape.
        let mut boxed = song("Boxed", None, None);
        let pictures = ["my sun.png", "sun.png"].map(crate::element::tests::picture);
        boxed.sections[0].elements = crate::element::tests::rich();
        boxed.sections[0].elements.list.extend(pictures);
        repo.save_song(None, boxed).unwrap();
        // On a master, whatever slides there are.
        let mut mastered = song("Mastered", None, None);
        let [logo, sky] =
            ["sun.png", "sky.png"].map(|name| image(name).image_ref().unwrap().clone());
        mastered.set_masters(crate::element::tests::masters(logo, sky));
        repo.save_presentation(mastered).unwrap();
        // Before its last edit, or deleted.
        let old = repo.save_song(None, song("Edited", sun(), None)).unwrap();
        let new = repo
            .save_song(Some(old), song("Edited", None, None))
            .unwrap();
        let deleted = repo.save_song(None, song("Deleted", sun(), None)).unwrap();
        repo.delete_song(deleted).unwrap();
        let mut theme = Theme::new("Morning");
        theme.background = sun();
        repo.save_theme(&theme).unwrap();
        // As one of the elements of a theme.
        let mut theme = Theme::new("With a logo");
        theme.elements.list = vec![crate::element::tests::picture("sun.png")];
        repo.save_theme(&theme).unwrap();

        let users = |file| repo.media_users(&file, &[]).unwrap().titles;
        assert_eq!(
            users(MediaFile::Image("sun.png".into())),
            [
                "Announcements",
                "Boxed",
                "Mastered",
                "Twice",
                "Morning",
                "With a logo"
            ]
        );
        assert_eq!(users(MediaFile::Image("sky.png".into())), ["Mastered"]);
        assert_eq!(users(MediaFile::Video("sun.mp4".into())), ["Moving"]);
        assert!(users(MediaFile::Video("sun.png".into())).is_empty());
        // The open schedule still has the song as it was.
        let sun = MediaFile::Image("sun.png".into());
        let scheduled = |items: &[_]| repo.media_users(&sun, items).unwrap().scheduled;
        assert!(scheduled(&[new, old]));
        assert!(!scheduled(&[new]));
    }

    fn titled(title: &str) -> MediaProperties {
        MediaProperties {
            title: title.into(),
            ..MediaProperties::default()
        }
    }

    #[test]
    fn a_file_keeps_its_properties_until_they_are_default_again_or_it_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library.sqlite");
        let mut repo = Repository::open(&path).unwrap();
        let image = MediaFile::Image("sun.png".into());
        // The same name in the other folder is another file.
        let video = MediaFile::Video("sun.png".into());
        let looped = MediaProperties {
            repeating: Some(false),
            aspect: Some(Aspect::Zoom),
            clip: Clip {
                start: 1_500,
                end: Some(9_250),
                level: Level {
                    percent: 40,
                    muted: true,
                },
            },
            ..titled("Sunrise")
        };
        repo.save_media(&image, &titled("Morning")).unwrap();
        repo.save_media(&video, &looped).unwrap();
        for aspect in ASPECTS {
            let to = MediaProperties {
                aspect: Some(aspect),
                ..looped.clone()
            };
            assert_eq!(repo.save_media(&video, &to).unwrap().get(&video), to);
        }
        let easter = Collection {
            id: Id([1; 16]),
            shelf: Shelf::Media,
            parent: None,
            name: "Easter".into(),
            kind: Kind::Items {
                matching: None,
                rules: Vec::new(),
                types: MediaTypes::All,
            },
        };
        repo.save_collection(&easter).unwrap();
        for file in [&image, &video] {
            repo.change_collection_media(easter.id, file, true).unwrap();
        }
        drop(repo);
        let mut repo = Repository::open(&path).unwrap();
        let book = repo.media_book().unwrap();
        assert_eq!(book.get(&image), titled("Morning"));
        assert_eq!(book.title(&video), "Sunrise");
        assert_eq!(book.get(&video).clip, looped.clip);
        let left = repo.forget_media(&video).unwrap();
        assert_eq!(left.title(&image), "Morning");
        assert_eq!(left.get(&video), MediaProperties::default());
        assert_eq!(left.title(&video), "sun");
        assert_eq!(
            repo.collection_media(easter.id).unwrap(),
            HashSet::from([image.clone()])
        );
        let none = MediaProperties::default();
        assert_eq!(
            repo.save_media(&image, &none).unwrap(),
            MediaBook::default()
        );
    }

    #[test]
    fn a_title_is_one_short_line_and_an_image_has_no_settings_of_a_video() {
        let image = MediaFile::Image("sun.png".into());
        let longest = "é".repeat(MAX_MEDIA_TITLE_CHARS);
        assert!(titled(&longest).is_valid(&image));
        for title in [&format!("{longest}é"), "two\nlines", " Sunrise"] {
            assert!(!titled(title).is_valid(&image), "{title:?}");
        }
        let repeats = MediaProperties {
            repeating: Some(true),
            ..titled("")
        };
        let mut quiet = titled("");
        quiet.clip.level.percent = 50;
        for own in [repeats, quiet] {
            assert!(own.is_valid(&MediaFile::Video("sun.mp4".into())));
            assert!(!own.is_valid(&image));
        }
    }

    /// A schema 14 library with a titled video: a current one without clips.
    fn schema14(path: &std::path::Path) -> MediaFile {
        let mut repo = Repository::open(path).unwrap();
        let file = MediaFile::Video("sun.mp4".into());
        repo.save_media(&file, &titled("Before")).unwrap();
        drop(repo);
        Connection::open(path)
            .unwrap()
            .execute_batch("DROP TABLE song_masters; DROP TABLE section_elements; DROP TABLE song_loops; ALTER TABLE media_files DROP COLUMN clip; PRAGMA user_version=14;")
            .unwrap();
        file
    }

    #[test]
    fn schema14_migration_plays_videos_whole_behind_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let file = schema14(&path);
        let repo = Repository::open(&path).unwrap();
        assert_eq!(library_schema(&path), Ok(newest_schema()));
        assert_eq!(repo.media_book().unwrap().get(&file), titled("Before"));
        let backup = dir.path().join("library.schema14-backup");
        assert_eq!(library_schema(&backup), Ok(14));
    }

    #[test]
    fn schema14_migration_abort_keeps_schema14_and_the_verified_backup() {
        const CHILD: &str = "SELA_ABORT_MIGRATION_SCHEMA15";
        if let Some(path) = std::env::var_os(CHILD) {
            let _ = Repository::open(std::path::Path::new(&path));
            panic!("schema 15 abort hook did not run");
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema14(&path);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::media::tests::schema14_migration_abort_keeps_schema14_and_the_verified_backup",
            ])
            .env(CHILD, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(library_schema(&path), Ok(14));
        assert_eq!(
            library_schema(&dir.path().join("library.schema14-backup")),
            Ok(14)
        );
    }

    /// A schema 13 library: a current one without the table of files.
    fn schema13(path: &std::path::Path) {
        let mut repo = Repository::open(path).unwrap();
        repo.save_song(None, song("Thirteen", None, None)).unwrap();
        drop(repo);
        Connection::open(path)
            .unwrap()
            .execute_batch("DROP TABLE song_masters; DROP TABLE section_elements; DROP TABLE song_loops; DROP TABLE media_files; PRAGMA user_version=13;")
            .unwrap();
    }

    #[test]
    fn schema13_migration_adds_no_properties_behind_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema13(&path);
        let mut repo = Repository::open(&path).unwrap();
        assert_eq!(library_schema(&path), Ok(newest_schema()));
        assert_eq!(repo.media_book().unwrap(), MediaBook::default());
        let file = MediaFile::Image("sun.png".into());
        repo.save_media(&file, &titled("After")).unwrap();
        let backup = dir.path().join("library.schema13-backup");
        assert_eq!(library_schema(&backup), Ok(13));
    }

    #[test]
    fn schema13_migration_abort_keeps_schema13_and_the_verified_backup() {
        const CHILD: &str = "SELA_ABORT_MIGRATION_SCHEMA14";
        if let Some(path) = std::env::var_os(CHILD) {
            let _ = Repository::open(std::path::Path::new(&path));
            panic!("schema 14 abort hook did not run");
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema13(&path);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::media::tests::schema13_migration_abort_keeps_schema13_and_the_verified_backup",
            ])
            .env(CHILD, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(library_schema(&path), Ok(13));
        assert_eq!(
            library_schema(&dir.path().join("library.schema13-backup")),
            Ok(13)
        );
    }
}
