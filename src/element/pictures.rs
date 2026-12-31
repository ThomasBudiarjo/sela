//! Pictures that fill elements, read and fitted for the workers that draw them
//! (`paint`). The cue worker, the tiles and the editor of a profile share one of
//! these, so what a tile has shown is ready when its slide goes live.
use crate::{
    background::{self, Aspect, ImageRef},
    images::{self, Substitute},
    profile::find_in,
    scene::Extent,
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

/// Fitted pictures kept, in bytes. The last one stays whatever it takes. On a 4K
/// output it holds four that fill the slide: the live one and those around it.
const BUDGET: usize = if cfg!(test) { 1 << 20 } else { 128 << 20 };

type Key = (ImageRef, Aspect, Extent);

#[derive(Default)]
pub struct Pictures {
    /// The profile, then the folders a file missing there is looked up in.
    folders: Option<(PathBuf, Vec<PathBuf>)>,
    /// Least recently used first. What cannot be shown is not kept: its file
    /// may be back the next time.
    kept: Mutex<VecDeque<(Key, Arc<[u8]>)>>,
}

impl Pictures {
    pub fn of(profile: PathBuf, others: Vec<PathBuf>) -> Self {
        Self {
            folders: Some((profile, others)),
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, VecDeque<(Key, Arc<[u8]>)>> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The files may be others now, or gone.
    pub fn forget(&self) {
        self.kept().clear();
    }

    /// Straight sRGB of exactly `size`, clear where the picture does not reach.
    /// Reads and decodes a file: never on the UI thread.
    pub fn get(
        &self,
        image: &ImageRef,
        aspect: Aspect,
        size: Extent,
    ) -> Result<Arc<[u8]>, Substitute> {
        let key = (image.clone(), aspect, size);
        {
            let mut kept = self.kept();
            if let Some(at) = kept.iter().position(|(k, _)| *k == key)
                && let Some(found) = kept.remove(at)
            {
                let rgba = found.1.clone();
                kept.push_back(found);
                return Ok(rgba);
            }
        }
        // Not locked while it reads: another worker may need what is kept.
        let (profile, others) = self.folders.as_ref().ok_or(Substitute::Missing)?;
        let rgba: Arc<[u8]> = find_in(profile, others, |folder| {
            let (from, rgba) = images::decode_background(folder, image)?;
            background::fit_clear(rgba, from, size, aspect).ok_or(Substitute::Invalid)
        })?
        .into();
        let mut kept = self.kept();
        kept.retain(|(k, _)| *k != key);
        kept.push_back((key, rgba.clone()));
        let bytes = |kept: &VecDeque<(Key, Arc<[u8]>)>| -> usize {
            kept.iter().map(|(_, rgba)| rgba.len()).sum()
        };
        while kept.len() > 1 && bytes(&kept) > BUDGET {
            kept.pop_front();
        }
        Ok(rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn size(width: u32, height: u32) -> Extent {
        Extent { width, height }
    }

    fn put(profile: &std::path::Path, name: &str, color: [u8; 4]) -> ImageRef {
        let folder = images::images_dir(profile);
        fs::create_dir_all(&folder).unwrap();
        let picture = image::RgbaImage::from_pixel(8, 4, image::Rgba(color));
        picture.save(folder.join(name)).unwrap();
        images::image_ref(profile, name).unwrap()
    }

    #[test]
    fn a_picture_is_read_once_and_looked_up_in_the_profiles_before() {
        let (now, before) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let old = put(before.path(), "old.png", [1, 2, 3, 255]);
        let pictures = Pictures::of(now.path().into(), vec![before.path().into()]);
        let get = |to| pictures.get(&old, Aspect::Stretch, to);
        assert_eq!(get(size(2, 1)).unwrap()[..], [1, 2, 3, 255, 1, 2, 3, 255]);
        fs::remove_file(images::images_dir(before.path()).join("old.png")).unwrap();
        assert!(get(size(2, 1)).is_ok(), "kept");
        assert_eq!(get(size(3, 1)), Err(Substitute::Missing));
        // Back, in the open profile this time: found without a restart.
        assert_eq!(put(now.path(), "old.png", [1, 2, 3, 255]), old);
        assert!(get(size(3, 1)).is_ok());
        put(now.path(), "old.png", [9, 9, 9, 255]);
        assert!(
            get(size(3, 1)).is_ok(),
            "kept until the files are looked at"
        );
        pictures.forget();
        assert_eq!(get(size(3, 1)), Err(Substitute::Changed));
        assert_eq!(get(size(4, 1)), Err(Substitute::Changed));
        let none = Pictures::default();
        assert_eq!(
            none.get(&old, Aspect::Zoom, size(1, 1)),
            Err(Substitute::Missing)
        );
    }

    #[test]
    fn the_pictures_used_longest_ago_make_room() {
        let dir = tempfile::tempdir().unwrap();
        let sun = put(dir.path(), "sun.png", [9, 9, 9, 255]);
        let pictures = Pictures::of(dir.path().into(), Vec::new());
        // Each a quarter of the budget.
        let side = |n: u32| size(256, 256 - n);
        for n in 0..4 {
            pictures.get(&sun, Aspect::Stretch, side(n)).unwrap();
        }
        pictures.get(&sun, Aspect::Stretch, side(0)).unwrap();
        pictures.get(&sun, Aspect::Stretch, side(4)).unwrap();
        let kept: Vec<_> = pictures
            .kept()
            .iter()
            .map(|(k, _)| 256 - k.2.height)
            .collect();
        assert_eq!(kept, [2, 3, 0, 4]);
        // One that is over it alone is still kept, for the next drawing.
        pictures.get(&sun, Aspect::Stretch, size(512, 513)).unwrap();
        assert_eq!(pictures.kept().len(), 1);
    }
}
