//! Which songs, presentations and themes show an image or video of the
//! profile, asked before its file is deleted (M2-06).
use super::*;
use crate::background::{Background, Fill};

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

    /// Its name without the extension (EW8-OBS-039).
    pub fn title(&self) -> &str {
        crate::videos::stem(self.name())
    }

    fn is_shown_by(&self, background: &Background) -> bool {
        match (self, &background.fill) {
            (Self::Image(name), Fill::Media(Some(image))) => image.name == *name,
            (Self::Video(name), Fill::Video { video, .. }) => video.name == *name,
            _ => false,
        }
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

const BACKGROUNDS: &str = "(SELECT song,revision,background FROM song_backgrounds UNION ALL SELECT song,revision,background FROM section_backgrounds)";

impl Repository {
    /// What has this background now, on a slide or behind all of them.
    /// `schedule` is the open one: its items keep the revision they were
    /// added at.
    pub fn media_users(&self, media: &MediaFile, schedule: &[Version]) -> Result<MediaUsers> {
        // `instr` finds the few rows worth decoding.
        let mut statement = self.db.prepare(&format!(
            "SELECT s.id,f.title,b.background FROM songs s JOIN {BACKGROUNDS} b ON b.song=s.id AND b.revision=s.head JOIN search_rows m ON m.song=s.id JOIN song_search f ON f.rowid=m.row WHERE s.deleted=0 AND instr(b.background,?)>0 ORDER BY f.title COLLATE NOCASE,s.id"
        ))?;
        let mut rows = statement.query([media.name().as_bytes()])?;
        let mut users = MediaUsers::default();
        let mut last = None;
        while let Some(row) = rows.next()? {
            let id = read_id(row.get(0)?)?;
            if last != Some(id) && media.is_shown_by(&background(row, 2)?) {
                users.titles.push(row.get(1)?);
                last = Some(id);
            }
        }
        let shows = |theme: &Theme| {
            theme
                .background
                .as_ref()
                .is_some_and(|b| media.is_shown_by(b))
        };
        let themes = self.themes()?.themes.into_iter().filter(shows);
        users.titles.extend(themes.map(|theme| theme.name));
        let mut statement = self.db.prepare(&format!(
            "SELECT background FROM {BACKGROUNDS} WHERE song=? AND revision=? AND instr(background,?)>0"
        ))?;
        for version in schedule {
            let item = params![&version.id.0[..], version.revision, media.name().as_bytes()];
            let mut rows = statement.query(item)?;
            while let Some(row) = rows.next()? {
                users.scheduled |= media.is_shown_by(&background(row, 0)?);
            }
        }
        Ok(users)
    }
}

fn background(row: &rusqlite::Row<'_>, column: usize) -> Result<Background> {
    let encoded = row.get_ref(column)?.as_blob().map_err(|_| Error::Corrupt)?;
    Background::decode(encoded).ok_or(Error::Corrupt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::background::{Aspect, VideoRef, tests::image};

    fn song(title: &str, master: Option<Background>, slide: Option<Background>) -> Song {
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
                lyrics: "sun.png".into(),
                format: SlideFormat::default(),
                background: slide,
            }],
            master,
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
            },
            aspect: Aspect::Stretch,
        };
        repo.save_song(None, song("Moving", Some(video("sun.mp4")), None))
            .unwrap();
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

        let users = |file| repo.media_users(&file, &[]).unwrap().titles;
        assert_eq!(
            users(MediaFile::Image("sun.png".into())),
            ["Announcements", "Twice", "Morning"]
        );
        assert_eq!(users(MediaFile::Video("sun.mp4".into())), ["Moving"]);
        assert!(users(MediaFile::Video("sun.png".into())).is_empty());
        // The open schedule still has the song as it was.
        let sun = MediaFile::Image("sun.png".into());
        let scheduled = |items: &[_]| repo.media_users(&sun, items).unwrap().scheduled;
        assert!(scheduled(&[new, old]));
        assert!(!scheduled(&[new]));
    }
}
