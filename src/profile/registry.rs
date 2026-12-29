//! The list of local profiles (M1-12b): names, folders and which one Sela
//! opens next.
//!
//! It lives in `sela-profiles/` beside the default profile folder, not inside
//! it, so moving or restoring the default profile never takes the others
//! along. New profiles get a folder there. A folder identifies its profile;
//! renaming changes only the name, and removing a profile only takes it off
//! the list (EW8-OBS-077: EasyWorship keeps the data folder).
//!
//! Several operators can run on different profiles, so every change reads the
//! file again and replaces it whole while holding a lock on the folder. A
//! damaged file is reported and never overwritten. Everything here blocks on
//! the disk: call it off the UI thread.
use super::{LockError, ProfileLock};
use std::{
    fs, io,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const DIR: &str = "sela-profiles";
const FILE: &str = "profiles.txt";
const HEADER: &str = "sela-profiles 1";
/// The first profile's name, as in EasyWorship; also in other UI languages.
pub const DEFAULT_NAME: &str = "Default";
pub const MAX_NAME_CHARS: usize = 60;
pub const MAX_PROFILES: usize = 64;
const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Another operator holds the list only while it writes it.
const LOCK_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    NameEmpty,
    NameTooLong,
    NameTaken,
    /// The profile left the list meanwhile.
    Gone,
    /// The only profile cannot be removed.
    Last,
    /// Open in this or another Sela.
    InUse,
    Full,
    /// The list is unreadable or from a newer Sela.
    Damaged,
    Io(io::ErrorKind),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profiles {
    pub list: Vec<Profile>,
    /// Folder of the profile the next start opens; always one of `list`.
    pub current: PathBuf,
}

impl Profiles {
    pub fn get(&self, folder: &Path) -> Option<&Profile> {
        self.list.iter().find(|p| p.folder == folder)
    }

    fn position(&self, folder: &Path) -> Result<usize, Error> {
        self.list
            .iter()
            .position(|p| p.folder == folder)
            .ok_or(Error::Gone)
    }

    /// `name` trimmed, if a profile other than `except` may take it.
    fn free_name(&self, name: &str, except: Option<&Path>) -> Result<String, Error> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(Error::NameEmpty);
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(Error::NameTooLong);
        }
        let key = name.to_lowercase();
        if self
            .list
            .iter()
            .any(|p| Some(p.folder.as_path()) != except && p.name.to_lowercase() == key)
        {
            return Err(Error::NameTaken);
        }
        Ok(name.to_owned())
    }

    fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != HEADER {
            return None;
        }
        let mut profiles = Self {
            list: Vec::new(),
            current: PathBuf::new(),
        };
        for line in lines {
            match line.split_once('=') {
                Some(("current", folder)) => profiles.current = folder.into(),
                Some(("profile", value)) => {
                    let (folder, name) = value.split_once('\t')?;
                    if folder.is_empty() || profiles.get(Path::new(folder)).is_some() {
                        return None;
                    }
                    let name = profiles.free_name(name, None).ok()?;
                    profiles.list.push(Profile {
                        name,
                        folder: folder.into(),
                    });
                }
                _ => {}
            }
        }
        if profiles.list.is_empty() || profiles.list.len() > MAX_PROFILES {
            return None;
        }
        if profiles.get(&profiles.current).is_none() {
            profiles.current = profiles.list[0].folder.clone();
        }
        Some(profiles)
    }

    fn render(&self) -> Result<String, Error> {
        let path = |folder: &Path| {
            folder
                .to_str()
                .filter(|text| !text.chars().any(char::is_control))
                .map(str::to_owned)
                .ok_or(Error::Io(io::ErrorKind::InvalidFilename))
        };
        let mut text = format!("{HEADER}\ncurrent={}\n", path(&self.current)?);
        for profile in &self.list {
            text += &format!("profile={}\t{}\n", path(&profile.folder)?, profile.name);
        }
        Ok(text)
    }
}

/// Where the list is kept.
#[derive(Clone, Debug)]
pub struct Registry {
    default: PathBuf,
    dir: PathBuf,
}

impl Registry {
    /// `default` is the default profile's folder.
    pub fn beside(default: &Path) -> Self {
        Self {
            default: default.to_owned(),
            dir: default.with_file_name(DIR),
        }
    }

    /// The list; before the first change, the default profile alone.
    pub fn load(&self) -> Result<Profiles, Error> {
        let file = match fs::File::open(self.dir.join(FILE)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Profiles {
                    list: vec![Profile {
                        name: DEFAULT_NAME.into(),
                        folder: self.default.clone(),
                    }],
                    current: self.default.clone(),
                });
            }
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(Error::Damaged);
        }
        String::from_utf8(bytes)
            .ok()
            .and_then(|text| Profiles::parse(&text))
            .ok_or(Error::Damaged)
    }

    /// Adds a profile with its own new, empty folder.
    pub fn create(&self, name: &str) -> Result<Profile, Error> {
        self.change(|profiles| {
            let name = profiles.free_name(name, None)?;
            if profiles.list.len() >= MAX_PROFILES {
                return Err(Error::Full);
            }
            let folder = self.new_folder(&name)?;
            let profile = Profile { name, folder };
            profiles.list.push(profile.clone());
            let made = profile.folder.clone();
            Ok((profile, Some(made)))
        })
    }

    /// Lists a folder made elsewhere, such as a restored backup, under its own
    /// name, numbered when that is taken. Returns the name.
    pub fn add(&self, folder: &Path) -> Result<String, Error> {
        self.change(|profiles| {
            if let Some(known) = profiles.get(folder) {
                return Ok((known.name.clone(), None));
            }
            if profiles.list.len() >= MAX_PROFILES {
                return Err(Error::Full);
            }
            let stem = folder.file_name().unwrap_or_default().to_string_lossy();
            let stem: String = stem.chars().filter(|c| !c.is_control()).collect();
            let name = (1..=MAX_PROFILES + 1)
                .find_map(|n| {
                    let number = match n {
                        1 => String::new(),
                        n => format!(" ({n})"),
                    };
                    let room = MAX_NAME_CHARS - number.chars().count();
                    let stem: String = stem.trim().chars().take(room).collect();
                    let name = format!("{}{number}", stem.trim_end());
                    profiles.free_name(&name, None).ok()
                })
                .ok_or(Error::NameTaken)?;
            profiles.list.push(Profile {
                name: name.clone(),
                folder: folder.to_owned(),
            });
            Ok((name, None))
        })
    }

    /// `open` are the folders this operator holds, the current one first: they
    /// may be renamed, while one open in another Sela may not.
    pub fn rename(&self, folder: &Path, name: &str, open: &[PathBuf]) -> Result<(), Error> {
        self.change(|profiles| {
            let at = profiles.position(folder)?;
            let name = profiles.free_name(name, Some(folder))?;
            let held = open.iter().any(|open| open == folder);
            let _lock = (!held).then(|| hold(folder)).transpose()?;
            profiles.list[at].name = name;
            Ok(((), None))
        })
    }

    /// Takes a profile off the list. Its folder and files stay.
    pub fn remove(&self, folder: &Path, open: &[PathBuf]) -> Result<(), Error> {
        self.change(|profiles| {
            let at = profiles.position(folder)?;
            if profiles.list.len() == 1 {
                return Err(Error::Last);
            }
            if open.iter().any(|open| open == folder) {
                return Err(Error::InUse);
            }
            let _held = hold(folder)?;
            profiles.list.remove(at);
            if profiles.current == folder {
                profiles.current = open
                    .first()
                    .filter(|open| profiles.get(open).is_some())
                    .unwrap_or(&profiles.list[0].folder)
                    .clone();
            }
            Ok(((), None))
        })
    }

    /// The next start opens `folder`.
    pub fn set_current(&self, folder: &Path) -> Result<(), Error> {
        self.change(|profiles| {
            profiles.position(folder)?;
            profiles.current = folder.to_owned();
            Ok(((), None))
        })
    }

    /// Applies `edit` to the list as it is on disk now and writes the result.
    /// `edit` also returns a folder it made, removed again when the list
    /// cannot be written.
    fn change<T>(
        &self,
        edit: impl FnOnce(&mut Profiles) -> Result<(T, Option<PathBuf>), Error>,
    ) -> Result<T, Error> {
        let _lock = self.lock()?;
        let mut profiles = self.load()?;
        let (value, made) = edit(&mut profiles)?;
        let written = profiles.render().and_then(|text| self.write(&text));
        if written.is_err()
            && let Some(made) = made
        {
            // Only while empty, which a folder made just now is.
            let _ = fs::remove_dir(made);
        }
        written.map(|()| value)
    }

    fn lock(&self) -> Result<ProfileLock, Error> {
        let end = Instant::now() + LOCK_WAIT;
        loop {
            match ProfileLock::acquire(&self.dir) {
                Ok(lock) => return Ok(lock),
                Err(LockError::Unavailable(error)) => return Err(error.into()),
                Err(LockError::Held) if Instant::now() >= end => {
                    return Err(Error::Io(io::ErrorKind::WouldBlock));
                }
                Err(LockError::Held) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    }

    fn write(&self, text: &str) -> Result<(), Error> {
        let temporary = self.dir.join("profiles.tmp");
        let written = fs::File::create(&temporary)
            .and_then(|mut file| {
                file.write_all(text.as_bytes())?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&temporary, self.dir.join(FILE)));
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        Ok(written?)
    }

    /// A folder that did not exist: a removed profile's data is never taken
    /// over by a new one of the same name.
    fn new_folder(&self, name: &str) -> Result<PathBuf, Error> {
        let stem = crate::bundle::file_stem(name);
        for attempt in 1..=1000u32 {
            let folder = self.dir.join(match attempt {
                1 => stem.clone(),
                n => format!("{stem} ({n})"),
            });
            match fs::create_dir(&folder) {
                Ok(()) => return Ok(folder),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err(Error::Io(io::ErrorKind::AlreadyExists))
    }
}

/// Keeps other operators out of `folder` during a change; `None` when the
/// folder is gone or cannot be locked, since then nobody has it open.
fn hold(folder: &Path) -> Result<Option<ProfileLock>, Error> {
    if !folder.is_dir() {
        return Ok(None);
    }
    match ProfileLock::acquire(folder) {
        Ok(lock) => Ok(Some(lock)),
        Err(LockError::Held) => Err(Error::InUse),
        Err(LockError::Unavailable(_)) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> (tempfile::TempDir, Registry, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let default = dir.path().join("sela");
        fs::create_dir(&default).unwrap();
        (dir, Registry::beside(&default), default)
    }

    fn names(registry: &Registry) -> Vec<String> {
        let list = registry.load().unwrap().list;
        list.into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn a_profile_is_made_renamed_chosen_and_removed_and_its_data_stays() {
        let (_dir, registry, default) = registry();
        let first = registry.load().unwrap();
        assert_eq!((first.list.len(), &first.current), (1, &default));
        assert_eq!(first.list[0].name, "Default");

        let youth = registry.create("  Youth: Friday ").unwrap();
        assert_eq!(youth.name, "Youth: Friday");
        assert!(youth.folder.is_dir());
        assert!(!youth.folder.starts_with(&default));
        fs::write(youth.folder.join("library.sqlite"), b"songs").unwrap();

        registry.set_current(&youth.folder).unwrap();
        registry.rename(&youth.folder, "Teens", &[]).unwrap();
        let now = registry.load().unwrap();
        assert_eq!(now.current, youth.folder, "a rename keeps the folder");
        assert_eq!(now.get(&youth.folder).unwrap().name, "Teens");

        registry
            .remove(&youth.folder, std::slice::from_ref(&default))
            .unwrap();
        let now = registry.load().unwrap();
        assert_eq!((now.list.len(), &now.current), (1, &default));
        assert_eq!(
            fs::read(youth.folder.join("library.sqlite")).unwrap(),
            b"songs"
        );
        // The same name again starts empty instead of finding the old data.
        let again = registry.create("Youth: Friday").unwrap();
        assert_ne!(again.folder, youth.folder);
        assert_eq!(fs::read_dir(&again.folder).unwrap().count(), 0);
    }

    #[test]
    fn a_name_must_be_present_short_and_unlike_any_other() {
        let (_dir, registry, default) = registry();
        let long = "é".repeat(MAX_NAME_CHARS);
        registry.create(&long).unwrap();
        for (name, error) in [
            (" \t", Error::NameEmpty),
            ("two\nlines", Error::NameEmpty),
            (&*format!("{long}é"), Error::NameTooLong),
            ("DEFAULT ", Error::NameTaken),
        ] {
            assert_eq!(registry.create(name), Err(error), "{name:?}");
        }
        let youth = registry.create("Youth").unwrap();
        assert_eq!(
            registry.rename(&youth.folder, "default", &[]),
            Err(Error::NameTaken)
        );
        // Its own name in another case is no collision.
        registry.rename(&default, "DEFAULT", &[]).unwrap();
        assert_eq!(names(&registry), ["DEFAULT", &long, "Youth"]);
    }

    #[test]
    fn a_profile_open_elsewhere_is_neither_renamed_nor_removed() {
        let (_dir, registry, default) = registry();
        let youth = registry.create("Youth").unwrap().folder;
        let lock = ProfileLock::acquire(&youth).unwrap();
        assert_eq!(registry.rename(&youth, "Teens", &[]), Err(Error::InUse));
        assert_eq!(
            registry.remove(&youth, std::slice::from_ref(&default)),
            Err(Error::InUse)
        );
        // The operator that has it open may rename it, but not remove it.
        registry
            .rename(&youth, "Teens", std::slice::from_ref(&youth))
            .unwrap();
        assert_eq!(
            registry.remove(&youth, std::slice::from_ref(&youth)),
            Err(Error::InUse)
        );
        assert_eq!(names(&registry), ["Default", "Teens"]);
        drop(lock);
        registry
            .remove(&youth, std::slice::from_ref(&default))
            .unwrap();
        assert_eq!(registry.remove(&default, &[]), Err(Error::Last));
        assert_eq!(registry.remove(&youth, &[]), Err(Error::Gone));
    }

    #[test]
    fn a_folder_made_elsewhere_is_listed_once_under_a_free_name() {
        let (dir, registry, _) = registry();
        registry.create("Church").unwrap();
        let folder = |parent: &str, name: &str| dir.path().join(parent).join(name);
        let usb = folder("usb", "church");
        assert_eq!(registry.add(&usb), Ok("church (2)".into()));
        assert_eq!(registry.add(&usb), Ok("church (2)".into()), "still one row");
        let long = "é".repeat(MAX_NAME_CHARS + 5);
        for parent in ["a", "b"] {
            registry.add(&folder(parent, &long)).unwrap();
        }
        let names = names(&registry);
        assert_eq!(names[..3], ["Default", "Church", "church (2)"]);
        assert_eq!(names[3], "é".repeat(MAX_NAME_CHARS));
        assert_eq!(names[4], format!("{} (2)", "é".repeat(MAX_NAME_CHARS - 4)));
    }

    #[test]
    fn a_damaged_or_newer_list_is_reported_and_left_as_it_is() {
        let (_dir, registry, default) = registry();
        registry.create("Youth").unwrap();
        let file = registry.dir.join(FILE);
        let good = fs::read_to_string(&file).unwrap();
        let folders = || fs::read_dir(&registry.dir).unwrap().count();
        let before = folders();
        for bad in [
            String::new(),
            good.replace("sela-profiles 1", "sela-profiles 2"),
            good.replace("Youth\n", "default\n"),
            HEADER.to_owned(),
        ] {
            fs::write(&file, &bad).unwrap();
            assert_eq!(registry.load(), Err(Error::Damaged), "{bad:?}");
            assert_eq!(registry.create("New"), Err(Error::Damaged));
            assert_eq!(registry.set_current(&default), Err(Error::Damaged));
            assert_eq!(fs::read_to_string(&file).unwrap(), bad);
        }
        assert_eq!(folders(), before, "a refused change leaves no folder");
        // An unknown key from a later build is no damage.
        fs::write(&file, format!("{good}color=red\n")).unwrap();
        assert_eq!(names(&registry), ["Default", "Youth"]);
    }

    #[test]
    fn a_list_that_cannot_be_written_leaves_no_new_folder() {
        let (_dir, registry, _) = registry();
        registry.create("Youth").unwrap();
        // A folder in the way of the temporary file, on every platform.
        fs::create_dir(registry.dir.join("profiles.tmp")).unwrap();
        assert!(matches!(registry.create("Teens"), Err(Error::Io(_))));
        assert!(!registry.dir.join("Teens").exists());
        assert_eq!(names(&registry), ["Default", "Youth"]);
    }

    #[test]
    fn changes_made_at_the_same_time_are_all_kept() {
        let (_dir, registry, _) = registry();
        std::thread::scope(|scope| {
            for n in 0..8 {
                let registry = registry.clone();
                scope.spawn(move || registry.create(&format!("P{n}")).unwrap());
            }
        });
        let mut names = names(&registry);
        names.sort();
        assert_eq!(
            names,
            ["Default", "P0", "P1", "P2", "P3", "P4", "P5", "P6", "P7"]
        );
    }
}
