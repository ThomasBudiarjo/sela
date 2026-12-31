//! U/I tests for bundles: the strict ZIP subset against hostile archives,
//! the manifest, and export/import/backup/restore on temporary profiles.
//! Hostile archives are built byte by byte here, not by the writer under
//! test.
use super::archive::{Archive, ArchiveError, Limits, Writer, safe_name};
use super::manifest::{self, Kind, Manifest, ManifestError, Role};
use super::*;
use crate::arrangement::{Occurrence, OccurrenceId, SectionId, Variant, VariantId};
use crate::background::Background;
use crate::schedule_file::{Item, ScriptureItem};
use crate::scripture::{Book, Snapshot, VerseId};
use crate::storage::{Id, Section, Song, Version};
use image::ImageEncoder;
use sha2::{Digest, Sha256};

const LIMITS: Limits = Limits {
    entries: 64,
    entry_bytes: 1024 * 1024,
    total_bytes: 4 * 1024 * 1024,
};

fn png(rgb: [u8; 3]) -> Vec<u8> {
    let (w, h) = (8u32, 4u32);
    let pixels: Vec<u8> = (0..w * h)
        .flat_map(|_| [rgb[0], rgb[1], rgb[2], 255])
        .collect();
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&pixels, w, h, image::ExtendedColorType::Rgba8)
        .unwrap();
    out
}

fn sha(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn hex_sha(bytes: &[u8]) -> String {
    manifest::hex(&sha(bytes))
}

fn put_image(profile: &Path, name: &str, bytes: &[u8]) -> ImageRef {
    let dir = images::images_dir(profile);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), bytes).unwrap();
    ImageRef {
        name: name.into(),
        sha256: sha(bytes),
    }
}

fn song(title: &str, image: Option<ImageRef>, font: Option<&str>) -> Song {
    let section = SectionId(Id([1; 16]));
    Song {
        masters: Default::default(),
        title: title.into(),
        authors: "Original author".into(),
        copyright: "© test".into(),
        license: String::new(),
        administrator: String::new(),
        song_number: String::new(),
        variants: vec![Variant {
            id: VariantId(Id([9; 16])),
            name: "Default".into(),
            occurrences: vec![Occurrence {
                id: OccurrenceId(Id([8; 16])),
                section,
            }],
        }],
        sections: vec![Section {
            elements: Default::default(),
            id: section,
            label: "Verse 1".into(),
            lyrics: format!("{title} line one\nline two"),
            format: SlideFormat {
                font: font.map(str::to_owned),
                ..SlideFormat::default()
            },
            background: None,
        }],
        master: image.map(Background::image),
        looping: false,
    }
}

fn item(n: u8, song: Song) -> Item {
    Item {
        source: Version {
            id: Id([n; 16]),
            revision: 1,
        },
        song,
        arrangement: None,
        theme: None,
        remarks: None,
    }
}

fn verses(translation: &str, redistributable: bool, position: usize) -> ScriptureItem {
    let john = Book::from_number(43).unwrap();
    ScriptureItem {
        position,
        title: format!("John 3:16 ({translation})"),
        snapshot: Snapshot {
            translation: translation.into(),
            name: "Synthetic".into(),
            language: "en".into(),
            redistributable,
            verses: vec![(VerseId::new(john, 3, 16).unwrap(), "Synthetic verse".into())],
        },
        theme: None,
        remarks: None,
    }
}

fn no() -> AtomicBool {
    AtomicBool::new(false)
}

/// Sorted relative paths of every file under `root`.
fn tree(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if fs::symlink_metadata(&path).unwrap().is_dir() {
                pending.push(path);
            } else {
                out.push(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    out.sort();
    out
}

/// Files and their bytes under `root`, for before/after comparisons.
fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    tree(root)
        .into_iter()
        .map(|rel| {
            let bytes = fs::read(under(root, &rel)).unwrap();
            (rel, bytes)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// A raw ZIP builder for hostile archives.

#[derive(Clone)]
struct Raw {
    name: Vec<u8>,
    /// Bytes as stored in the archive (already compressed for method 8).
    data: Vec<u8>,
    method: u16,
    crc: u32,
    size: u32,
    flags: u16,
    made_by: u16,
    external: u32,
    /// Name written in the local header, when it should differ.
    local_name: Option<Vec<u8>>,
    /// Central record only, pointing at entry k's local header.
    alias: Option<usize>,
    extra: Vec<u8>,
}

fn raw(name: &str, data: &[u8]) -> Raw {
    Raw {
        name: name.as_bytes().to_vec(),
        data: data.to_vec(),
        method: 0,
        crc: crc32fast::hash(data),
        size: data.len() as u32,
        flags: 1 << 11,
        made_by: (3 << 8) | 20,
        external: 0o100_644 << 16,
        local_name: None,
        alias: None,
        extra: Vec::new(),
    }
}

fn deflated(name: &str, plain: &[u8]) -> Raw {
    let mut entry = raw(name, plain);
    entry.data = miniz_oxide::deflate::compress_to_vec(plain, 6);
    entry.method = 8;
    entry
}

fn build(entries: &[Raw], trailing: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut offsets = Vec::new();
    for e in entries {
        if e.alias.is_some() {
            offsets.push(0);
            continue;
        }
        offsets.push(out.len() as u32);
        let name = e.local_name.as_ref().unwrap_or(&e.name);
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(20u16.to_le_bytes());
        out.extend(e.flags.to_le_bytes());
        out.extend(e.method.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(e.crc.to_le_bytes());
        out.extend((e.data.len() as u32).to_le_bytes());
        out.extend(e.size.to_le_bytes());
        out.extend((name.len() as u16).to_le_bytes());
        out.extend((e.extra.len() as u16).to_le_bytes());
        out.extend(name);
        out.extend(&e.extra);
        out.extend(&e.data);
    }
    let cd_offset = out.len() as u32;
    for (i, e) in entries.iter().enumerate() {
        let offset = match e.alias {
            Some(k) => offsets[k],
            None => offsets[i],
        };
        let compressed = match e.alias {
            Some(k) => entries[k].data.len(),
            None => e.data.len(),
        } as u32;
        out.extend(0x0201_4b50u32.to_le_bytes());
        out.extend(e.made_by.to_le_bytes());
        out.extend(20u16.to_le_bytes());
        out.extend(e.flags.to_le_bytes());
        out.extend(e.method.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend(e.crc.to_le_bytes());
        out.extend(compressed.to_le_bytes());
        out.extend(e.size.to_le_bytes());
        out.extend((e.name.len() as u16).to_le_bytes());
        out.extend((e.extra.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(e.external.to_le_bytes());
        out.extend(offset.to_le_bytes());
        out.extend(&e.name);
        out.extend(&e.extra);
    }
    let cd_size = out.len() as u32 - cd_offset;
    out.extend(trailing);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend((entries.len() as u16).to_le_bytes());
    out.extend(cd_size.to_le_bytes());
    out.extend(cd_offset.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

fn open_raw(bytes: &[u8], limits: Limits) -> Result<Archive, ArchiveError> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.zip");
    fs::write(&path, bytes).unwrap();
    Archive::open(File::open(&path).unwrap(), limits)
}

fn extract_all(bytes: &[u8], limits: Limits) -> Result<Vec<Vec<u8>>, ArchiveError> {
    let mut archive = open_raw(bytes, limits)?;
    (0..archive.entries().len())
        .map(|i| archive.read(i, &|| false).map(|(b, _)| b))
        .collect()
}

#[test]
fn safe_names_stay_inside_and_mean_the_same_everywhere() {
    for good in [
        "manifest.json",
        "images/Sunrise (2).png",
        "Schedules/Évening/Sunday.selaschedule",
        "Resources/Images/日本.jpg",
        "a/b/c/d/e/f/g/h",
    ] {
        assert!(safe_name(good), "{good}");
    }
    let long = "x".repeat(241);
    for bad in [
        "",
        "/etc/passwd",
        "../x",
        "a/../b",
        "a/./b",
        "a//b",
        "a/",
        "C:/x",
        "c:x",
        "a\\..\\b",
        "CON",
        "con.txt",
        "images/NUL.png",
        "Com1",
        "a.",
        "a ",
        " a",
        "x\u{0}y",
        "x\ny",
        "a*b",
        "a?b",
        "a<b",
        "a|b",
        "a\"b",
        "a/b/c/d/e/f/g/h/i",
        long.as_str(),
    ] {
        assert!(!safe_name(bad), "{bad:?}");
    }
}

#[test]
fn written_archives_round_trip_stored_and_deflated_entries() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.zip");
    // Larger than one copy chunk and compressible, plus incompressible bytes.
    let text: Vec<u8> = (0..700_000u32)
        .map(|i| b"abcab"[(i % 5) as usize])
        .collect();
    let noise: Vec<u8> = (0..300_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    let mut writer = Writer::new(File::create(&path).unwrap());
    let a = writer.add_bytes("text.txt", true, &text).unwrap();
    let b = writer.add_bytes("dir/noise.bin", false, &noise).unwrap();
    let c = writer.add_bytes("empty", true, &[]).unwrap();
    writer.finish().unwrap();
    assert_eq!(a.sha256, sha(&text));
    assert_eq!(b.size, noise.len() as u64);
    assert_eq!(c.size, 0);
    assert!(
        fs::metadata(&path).unwrap().len() < 400_000,
        "the text entry is compressed"
    );
    let mut archive = Archive::open(File::open(&path).unwrap(), LIMITS).unwrap();
    let names: Vec<_> = archive.entries().iter().map(|e| e.name.clone()).collect();
    assert_eq!(names, ["text.txt", "dir/noise.bin", "empty"]);
    let (back, digest) = archive.read(0, &|| false).unwrap();
    assert_eq!(back, text);
    assert_eq!(digest.sha256, a.sha256);
    assert_eq!(archive.read(1, &|| false).unwrap().0, noise);
    assert!(archive.read(2, &|| false).unwrap().0.is_empty());
}

#[test]
fn the_writer_refuses_unsafe_or_colliding_names_and_oversized_sources() {
    let dir = tempfile::tempdir().unwrap();
    let mut writer = Writer::new(File::create(dir.path().join("a.zip")).unwrap());
    assert!(matches!(
        writer.add_bytes("../evil", false, b"x"),
        Err(ArchiveError::UnsafeName(_))
    ));
    writer.add_bytes("Images/A.png", false, b"x").unwrap();
    assert!(matches!(
        writer.add_bytes("images/a.PNG", false, b"x"),
        Err(ArchiveError::DuplicateName(_))
    ));
    assert!(matches!(
        writer.add_bytes("Images/A.png/inner", false, b"x"),
        Err(ArchiveError::DuplicateName(_))
    ));
    let mut big: &[u8] = &[0u8; 100];
    assert!(matches!(
        writer.add("big", true, &mut big, 99, &|| false),
        Err(ArchiveError::TooLarge(_))
    ));
}

#[test]
fn hostile_names_links_and_folders_are_refused() {
    for name in ["../escape.txt", "/abs.txt", "C:/win.txt", "a\\..\\b", "CON"] {
        let bytes = build(&[raw(name, b"x")], &[]);
        assert!(
            matches!(open_raw(&bytes, LIMITS), Err(ArchiveError::UnsafeName(_))),
            "{name}"
        );
    }
    let mut link = raw("link", b"/etc/passwd");
    link.external = 0o120_777 << 16;
    assert!(matches!(
        open_raw(&build(&[link], &[]), LIMITS),
        Err(ArchiveError::Unsupported(_))
    ));
    // Permission bits without a file type (Python's zipfile) are a file.
    let mut plain = raw("plain", b"x");
    plain.external = 0o600 << 16;
    assert!(open_raw(&build(&[plain], &[]), LIMITS).is_ok());
    let mut folder = raw("folder", b"");
    folder.external = 0x10;
    folder.made_by = 20;
    assert!(matches!(
        open_raw(&build(&[folder], &[]), LIMITS),
        Err(ArchiveError::Unsupported(_))
    ));
    // A CP437 (no UTF-8 flag) name with high bytes is ambiguous.
    let mut cp437 = raw("x", b"x");
    cp437.name = vec![b'a', 0x82];
    cp437.flags = 0;
    assert!(matches!(
        open_raw(&build(&[cp437], &[]), LIMITS),
        Err(ArchiveError::UnsafeName(_))
    ));
}

#[test]
fn duplicate_and_conflicting_names_are_refused() {
    let cases = [
        vec![raw("a.txt", b"1"), raw("a.txt", b"2")],
        vec![raw("Readme.TXT", b"1"), raw("readme.txt", b"2")],
        vec![raw("a", b"1"), raw("a/b", b"2")],
        vec![raw("A/b", b"1"), raw("a", b"2")],
    ];
    for entries in cases {
        assert!(matches!(
            open_raw(&build(&entries, &[]), LIMITS),
            Err(ArchiveError::DuplicateName(_))
        ));
    }
}

#[test]
fn unsupported_zip_features_are_refused() {
    let mut encrypted = raw("a", b"x");
    encrypted.flags |= 1;
    let mut descriptor = raw("a", b"x");
    descriptor.flags |= 1 << 3;
    let mut bzip2 = raw("a", b"x");
    bzip2.method = 12;
    let mut zip64 = raw("a", b"x");
    zip64.extra = vec![1, 0, 0, 0];
    for entry in [encrypted, descriptor, bzip2, zip64] {
        assert!(matches!(
            open_raw(&build(&[entry], &[]), LIMITS),
            Err(ArchiveError::Unsupported(_))
        ));
    }
    let mut cut = raw("a", b"x");
    cut.extra = vec![9, 9, 4, 0, 1];
    assert!(matches!(
        open_raw(&build(&[cut], &[]), LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
}

#[test]
fn structural_damage_is_refused() {
    assert_eq!(
        open_raw(b"just some text that is long enough", LIMITS).err(),
        Some(ArchiveError::NotArchive)
    );
    // Bytes between the central directory and the end record.
    let gap = build(&[raw("a", b"x")], b"junk");
    assert!(matches!(
        open_raw(&gap, LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
    // Truncated: the end record is gone.
    let whole = build(&[raw("a", b"hello")], &[]);
    assert_eq!(
        open_raw(&whole[..whole.len() - 3], LIMITS).err(),
        Some(ArchiveError::NotArchive)
    );
    // The local header names another file than the central record.
    let mut renamed = raw("a.txt", b"x");
    renamed.local_name = Some(b"b.txt".to_vec());
    assert!(matches!(
        open_raw(&build(&[renamed], &[]), LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
    // Stored entries cannot have two sizes.
    let mut sizes = raw("a", b"xyz");
    sizes.size = 2;
    assert!(matches!(
        open_raw(&build(&[sizes], &[]), LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
}

#[test]
fn overlapping_entries_cannot_reuse_one_payload() {
    let mut alias = raw("b.txt", b"x");
    alias.alias = Some(0);
    let bytes = build(&[raw("a.txt", b"x"), alias], &[]);
    // The local header names a.txt, so the alias is refused either way.
    assert!(matches!(
        open_raw(&bytes, LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
    // Same name in the alias: a duplicate as well as a shared payload.
    let mut same = raw("a.txt", b"x");
    same.alias = Some(0);
    let bytes = build(&[raw("a.txt", b"x"), same], &[]);
    assert!(open_raw(&bytes, LIMITS).is_err());
}

#[test]
fn declared_sizes_are_bounded_before_reading() {
    let entry = raw("big", &[7u8; 2000]);
    let small = Limits {
        entries: 4,
        entry_bytes: 1000,
        total_bytes: 10_000,
    };
    assert_eq!(
        open_raw(&build(std::slice::from_ref(&entry), &[]), small).err(),
        Some(ArchiveError::TooLarge("big".into()))
    );
    let total = Limits {
        entries: 4,
        entry_bytes: 5000,
        total_bytes: 3000,
    };
    let two = [entry, raw("big2", &[1u8; 2000])];
    assert_eq!(
        open_raw(&build(&two, &[]), total).err(),
        Some(ArchiveError::TooLarge(String::new()))
    );
    let few = Limits {
        entries: 1,
        ..LIMITS
    };
    assert_eq!(
        open_raw(&build(&two, &[]), few).err(),
        Some(ArchiveError::TooManyEntries)
    );
}

#[test]
fn a_deflate_bomb_stops_at_its_declared_size() {
    // 64 MiB of zeros compress to about 64 KiB; it declares 1000 bytes.
    let plain = vec![0u8; 64 * 1024 * 1024];
    let mut bomb = deflated("bomb", &plain);
    drop(plain);
    bomb.size = 1000;
    let bytes = build(&[bomb], &[]);
    let started = std::time::Instant::now();
    let mut archive = open_raw(&bytes, LIMITS).unwrap();
    let mut sink = Vec::new();
    assert_eq!(
        archive.extract(0, &mut sink, &|| false).err(),
        Some(ArchiveError::TooLarge("bomb".into()))
    );
    assert!(
        sink.len() <= 1000,
        "nothing past the declared size is written"
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn checksums_and_compressed_data_are_verified() {
    let mut wrong_crc = raw("a", b"hello");
    wrong_crc.crc ^= 1;
    assert_eq!(
        extract_all(&build(&[wrong_crc], &[]), LIMITS).err(),
        Some(ArchiveError::Checksum("a".into()))
    );
    let mut short = deflated("a", b"hello hello hello");
    short.size += 5;
    assert!(matches!(
        extract_all(&build(&[short], &[]), LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
    let mut damaged = deflated("a", &[b'z'; 5000]);
    damaged.data.truncate(damaged.data.len() / 2);
    assert!(matches!(
        extract_all(&build(&[damaged], &[]), LIMITS),
        Err(ArchiveError::Malformed(_))
    ));
    let mut garbage = deflated("a", b"x");
    garbage.data = vec![0xff; 32];
    assert!(extract_all(&build(&[garbage], &[]), LIMITS).is_err());
    let good = [raw("a", b"stored"), deflated("b", &vec![b'q'; 300_000])];
    let out = extract_all(&build(&good, &[]), LIMITS).unwrap();
    assert_eq!(out[0], b"stored");
    assert_eq!(out[1], vec![b'q'; 300_000]);
}

// ---------------------------------------------------------------------------
// Manifest.

fn manifest_value(manifest: &Manifest) -> serde_json::Value {
    serde_json::from_slice(&manifest::encode(manifest)).unwrap()
}

fn sample_manifest() -> Manifest {
    let image = png([1, 2, 3]);
    Manifest {
        kind: Kind::Schedule,
        generator: "Sela test".into(),
        title: "Sunday".into(),
        files: vec![
            manifest::FileRecord {
                path: manifest::SCHEDULE_PATH.into(),
                size: 10,
                sha256: [1; 32],
                role: Role::Schedule,
            },
            manifest::FileRecord {
                path: "images/Sunrise.png".into(),
                size: image.len() as u64,
                sha256: sha(&image),
                role: Role::Image,
            },
        ],
        images: vec![
            manifest::ImageRecord {
                name: "Sunrise.png".into(),
                sha256: sha(&image),
                embedded: true,
            },
            manifest::ImageRecord {
                name: "Gone.png".into(),
                sha256: [3; 32],
                embedded: false,
            },
        ],
        videos: Vec::new(),
        fonts: vec![FontRecord {
            family: "Synthetic Serif".into(),
            installed: Some(false),
        }],
        omitted: vec![Omitted {
            title: "John 3:16 (RST)".into(),
            translation: "RST".into(),
        }],
        library_schema: None,
    }
}

#[test]
fn manifests_round_trip_and_unknown_fields_are_ignored() {
    let original = sample_manifest();
    assert_eq!(
        manifest::decode(&manifest::encode(&original)).unwrap(),
        original
    );
    let mut value = manifest_value(&original);
    value["future_field"] = serde_json::json!({"x": 1});
    assert_eq!(
        manifest::decode(&serde_json::to_vec(&value).unwrap()).unwrap(),
        original
    );
    let text = String::from_utf8(manifest::encode(&original)).unwrap();
    assert!(text.contains("\"format\": \"sela-bundle\""));
    assert!(
        text.contains("\"embedded\": false"),
        "fonts say they are not embedded"
    );
}

#[test]
fn malformed_or_newer_manifests_are_refused() {
    let original = sample_manifest();
    let decode = |value: serde_json::Value| manifest::decode(&serde_json::to_vec(&value).unwrap());
    let mut newer = manifest_value(&original);
    newer["version"] = (manifest::VERSION + 1).into();
    assert_eq!(
        decode(newer),
        Err(ManifestError::Newer(manifest::VERSION + 1))
    );
    let mut format = manifest_value(&original);
    format["format"] = "zip".into();
    assert!(matches!(decode(format), Err(ManifestError::Malformed(_))));
    let mut traversal = manifest_value(&original);
    traversal["files"][1]["path"] = "images/../../evil.png".into();
    assert!(matches!(decode(traversal), Err(ManifestError::Path(_))));
    let mut wrong_place = manifest_value(&original);
    wrong_place["files"][1]["path"] = "Resources/Images/Sunrise.png".into();
    assert!(matches!(decode(wrong_place), Err(ManifestError::Path(_))));
    let mut duplicate = manifest_value(&original);
    duplicate["files"][1]["path"] = "schedule.SELASCHEDULE".into();
    duplicate["files"][1]["role"] = "schedule".into();
    assert!(decode(duplicate).is_err());
    let mut bad_sha = manifest_value(&original);
    bad_sha["files"][0]["sha256"] = "abc".into();
    assert!(matches!(decode(bad_sha), Err(ManifestError::Malformed(_))));
    let mut unlisted = manifest_value(&original);
    unlisted["images"][0]["embedded"] = false.into();
    assert!(
        matches!(decode(unlisted), Err(ManifestError::Path(_))),
        "an image file no image record describes"
    );
    let mut font = manifest_value(&original);
    font["fonts"][0]["embedded"] = true.into();
    assert!(matches!(decode(font), Err(ManifestError::Malformed(_))));
    let mut no_schedule = manifest_value(&original);
    no_schedule["files"].as_array_mut().unwrap().remove(0);
    assert!(matches!(
        decode(no_schedule),
        Err(ManifestError::Malformed(_))
    ));
    assert!(manifest::decode(b"not json").is_err());
    assert!(manifest::decode(&vec![b' '; manifest::MAX_BYTES + 1]).is_err());
}

#[test]
fn manifest_paths_follow_the_profile_layout() {
    use manifest::allowed;
    assert!(allowed(
        Kind::Profile,
        Role::Image,
        "Resources/Images/A.png"
    ));
    assert!(!allowed(
        Kind::Profile,
        Role::Image,
        "Resources/Images/a/A.png"
    ));
    assert!(!allowed(
        Kind::Profile,
        Role::Image,
        "Resources/Images/A.gif"
    ));
    assert!(allowed(
        Kind::Profile,
        Role::Schedule,
        "Schedules/x/y.selaschedule"
    ));
    assert!(!allowed(Kind::Profile, Role::Schedule, "Schedules/y.txt"));
    assert!(!allowed(Kind::Profile, Role::Library, "Library.sqlite"));
    assert!(allowed(
        Kind::Profile,
        Role::Scripture,
        "Scripture/NIV.selabible"
    ));
    assert!(!allowed(
        Kind::Profile,
        Role::Scripture,
        "Scripture/.selabible"
    ));
    assert!(!allowed(Kind::Schedule, Role::Library, "library.sqlite"));
    assert!(!allowed(Kind::Schedule, Role::Image, "images/../x.png"));
}

// ---------------------------------------------------------------------------
// Standalone schedules.

struct Machine {
    _dir: tempfile::TempDir,
    profile: PathBuf,
}

/// A profile at a machine-specific place, as two machines would have.
fn machine(depth: &[&str]) -> Machine {
    let dir = tempfile::tempdir().unwrap();
    let profile = depth
        .iter()
        .fold(dir.path().to_path_buf(), |p, part| p.join(part));
    fs::create_dir_all(&profile).unwrap();
    Machine { _dir: dir, profile }
}

fn fonts_with(catalog: Option<&Path>) -> Fonts {
    let fonts = Fonts::new();
    if let Some(dir) = catalog {
        fonts.install_catalog(crate::fonts::Catalog::scan([dir.to_path_buf()]));
    }
    fonts
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn sunday(source: &Machine) -> (ScheduleFile, ImageRef, ImageRef) {
    let sunrise = put_image(&source.profile, "Sunrise.png", &png([200, 120, 40]));
    let missing = ImageRef {
        name: "Gone.png".into(),
        sha256: sha(&png([9, 9, 9])),
    };
    let mut themed = item(2, song("Harbor Light", None, None));
    let mut theme = crate::theme::Theme::new("Evening");
    theme.background = Some(Background::image(sunrise.clone()));
    theme.format.font = Some("Synthetic Missing Serif".into());
    themed.theme = Some(crate::schedule::ItemTheme::new(theme, true));
    let file = ScheduleFile {
        title: "Sunday Service".into(),
        items: vec![
            item(
                1,
                song("Morning Song", Some(sunrise.clone()), Some("DejaVu Sans")),
            ),
            themed,
            item(3, song("Faded Hymn", Some(missing.clone()), None)),
        ],
        scripture: vec![
            verses("SYN", true, 1),
            verses("RESTRICTED", false, 3),
            verses("SYN", true, 5),
        ],
    };
    (file, sunrise, missing)
}

fn export(source: &Machine, file: &ScheduleFile, package: &Path) -> ExportSummary {
    export_schedule(
        &source.profile,
        file,
        package,
        &Fonts::new(),
        ExportOptions::default(),
        &no(),
    )
    .unwrap()
}

/// Deterministic video bytes; bundles never probe the codec, so any bytes do.
fn clip(seed: u8, len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| seed.wrapping_add((i as u32).wrapping_mul(31) as u8))
        .collect()
}

fn put_video(profile: &Path, name: &str, bytes: &[u8]) -> VideoRef {
    let dir = videos::videos_dir(profile);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(name), bytes).unwrap();
    videos::video_ref(profile, name).unwrap()
}

/// A picture behind all verses of an item, another behind one slide of them.
#[test]
fn pictures_and_fonts_behind_verses_go_along() {
    let source = machine(&["home", "ana", "sela"]);
    let target = machine(&["D", "Church Data", "Profiles", "sela"]);
    let look = |name: &str, shade| {
        let mut theme = crate::theme::Theme::new(name);
        let picture = put_image(&source.profile, name, &png([shade, 9, 9]));
        theme.background = Some(Background::image(picture));
        theme.format.font = Some(format!("Font of {name}"));
        theme
    };
    // Its text boxes name a font that its words do not.
    let mut boxed = self::item(1, song("Boxes", None, None));
    boxed.song.sections[0].elements = crate::element::tests::rich();
    // And one is a picture, of which the other machine has another by its name.
    let sun = put_image(&source.profile, "Sun.png", &png([200, 9, 9]));
    put_image(&target.profile, "Sun.png", &png([9, 200, 9]));
    let sun = crate::element::Element::picture(sun, crate::element::tests::FRAME);
    boxed.song.sections[0].elements.list.push(sun);
    // As are those of its masters, whether a slide shows them or not.
    let church = put_image(&source.profile, "Church.png", &png([9, 200, 200]));
    let sky = put_image(&source.profile, "Sky.png", &png([90, 90, 250]));
    put_image(&target.profile, "Church.png", &png([1, 2, 3]));
    put_image(&target.profile, "Sky.png", &png([3, 2, 1]));
    let masters = crate::element::tests::masters(church, sky);
    boxed.song.set_masters(masters);
    let mut item = verses("SYN", true, 0);
    let verse = item.snapshot.verses[0].0;
    let all = crate::schedule::ItemTheme::new(look("All.png", 40), false);
    let mut one = look("One.png", 80);
    // A theme has a text box and a picture of its own.
    let logo = put_image(&source.profile, "Logo.png", &png([9, 9, 120]));
    put_image(&target.profile, "Logo.png", &png([120, 9, 9]));
    let mut words = crate::element::Element::text(crate::element::tests::FRAME);
    words.words = "Church".into();
    words.format.font = Some("Font of the box".into());
    let logo = crate::element::Element::picture(logo, crate::element::tests::FRAME);
    one.elements.list = vec![words, logo];
    item.theme = Some(all.with_verse((verse, 0), one));
    let mut church = crate::theme::Theme::new("Church");
    let mut words = crate::element::Element::text(crate::element::tests::FRAME);
    words.words = "Church".into();
    words.format.font = Some("Font of the song".into());
    church.elements.list = vec![words];
    boxed.theme = Some(crate::schedule::ItemTheme::new(church, true));
    let file = ScheduleFile {
        title: "Verses".into(),
        items: vec![boxed],
        scripture: vec![item],
    };
    let package = source.profile.join("Verses.selapackage");
    let summary = export(&source, &file, &package);
    assert_eq!(
        summary.embedded,
        [
            "Church.png",
            "Sky.png",
            "Sun.png",
            "All.png",
            "One.png",
            "Logo.png"
        ]
    );
    let fonts = summary.fonts.iter().map(|font| font.family.as_str());
    let fonts: Vec<&str> = fonts.collect();
    let wanted = [
        "Inter",
        "Font of the master",
        "Font of the song",
        "Font of All.png",
        "Font of One.png",
        "Font of the box",
    ];
    assert_eq!(fonts, wanted);
    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(imported.added, ["All.png", "One.png"]);
    let mut opened = schedule_file::read(&imported.schedule).unwrap();
    let song = opened.items[0].song.fills_mut();
    let pictures = song.filter(|fill| fill.image_ref().is_some());
    let mut pictures = pictures.collect::<Vec<_>>().into_iter();
    let look = opened.scripture[0].theme.as_mut().unwrap();
    let theme = look.themes_mut().last().unwrap();
    for (name, picture) in [
        ("Church.png", pictures.next().unwrap()),
        ("Sky.png", pictures.next().unwrap()),
        ("Sun.png", pictures.next().unwrap()),
        ("Logo.png", theme.fills_mut().last().unwrap()),
    ] {
        let stored = picture.image_ref().unwrap().clone();
        assert_ne!(stored.name, name);
        assert!(images::decode_background(&target.profile, &stored).is_ok());
        if let Fill::Media(Some(image)) = &mut picture.fill {
            image.name = name.into();
        }
    }
    assert_eq!(opened, file);
}

/// A schedule pinning a video on a song master and one on a theme snapshot.
/// The motion clip spans two writer chunks, so its copy really streams.
fn video_service(source: &Machine) -> (ScheduleFile, VideoRef, VideoRef) {
    let motion = put_video(&source.profile, "Motion.mp4", &clip(0x5a, 300_000));
    let backdrop = put_video(&source.profile, "Backdrop.mp4", &clip(0xa5, 120_000));
    let mut hymn = song("Motion Hymn", None, None);
    hymn.master = Some(Background::video(motion.clone()));
    let mut themed = item(2, song("Harbor Light", None, None));
    let mut theme = crate::theme::Theme::new("Evening");
    theme.background = Some(Background::video(backdrop.clone()));
    themed.theme = Some(crate::schedule::ItemTheme::new(theme, true));
    let file = ScheduleFile {
        title: "Video Service".into(),
        items: vec![item(1, hymn), themed],
        scripture: Vec::new(),
    };
    (file, motion, backdrop)
}

#[test]
fn a_standalone_schedule_round_trips_into_a_profile_on_another_machine() {
    let source = machine(&["home", "ana", "sela"]);
    let target = machine(&["D", "Church Data", "Profiles", "sela"]);
    let (file, sunrise, missing) = sunday(&source);
    let package = source.profile.join("Sunday.selapackage");
    let fonts = fonts_with(Some(&fixtures()));
    let summary = export_schedule(
        &source.profile,
        &file,
        &package,
        &fonts,
        ExportOptions::default(),
        &no(),
    )
    .unwrap();
    assert_eq!(summary.items, 5, "three songs and two shareable passages");
    assert_eq!(summary.embedded, ["Sunrise.png"]);
    assert_eq!(
        summary.not_embedded,
        [("Gone.png".to_owned(), Substitute::Missing)]
    );
    assert_eq!(
        summary.fonts,
        [
            FontRecord {
                family: "DejaVu Sans".into(),
                installed: Some(true)
            },
            FontRecord {
                family: "Synthetic Missing Serif".into(),
                installed: Some(false)
            },
        ]
    );
    assert_eq!(summary.omitted.len(), 1);
    assert_eq!(summary.omitted[0].translation, "RESTRICTED");
    assert_eq!(summary.bytes, fs::metadata(&package).unwrap().len());
    assert!(
        tree(&source.profile)
            .iter()
            .all(|p| !p.contains(".sela-export-")),
        "no temporary file is left"
    );

    assert!(snapshot(&target.profile).is_empty());
    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(imported.added, ["Sunrise.png"]);
    assert!(imported.renamed.is_empty() && imported.reused.is_empty());
    assert_eq!(imported.not_included, ["Gone.png"]);
    assert_eq!(imported.fonts, summary.fonts);
    assert_eq!(imported.omitted, summary.omitted);
    assert_eq!(
        imported.schedule,
        target
            .profile
            .join("Schedules")
            .join("Sunday Service.selaschedule")
    );
    assert_eq!(
        fs::read(images::images_dir(&target.profile).join("Sunrise.png")).unwrap(),
        png([200, 120, 40]),
        "byte for byte, so the pin holds"
    );
    let opened = schedule_file::read(&imported.schedule).unwrap();
    // The restricted passage is gone and the order of the rest is kept.
    let mut expected = file.clone();
    expected.scripture.remove(1);
    expected.scripture[1].position = 4;
    assert_eq!(opened, expected);
    assert_eq!(image_refs(&opened), [sunrise, missing.clone()]);
    // Preflight on the new machine explains the missing image and font.
    let songs: Vec<Song> = opened.items.iter().map(|i| i.song.clone()).collect();
    let report = crate::preflight::check(
        &target.profile,
        &songs,
        &fonts_with(Some(&target.profile)),
        &|| false,
    )
    .unwrap();
    assert_eq!(report.items.len(), 2);
    assert_eq!(report.items[0].fonts[0].family, "DejaVu Sans");
    assert_eq!(report.items[1].images[0].image, missing);
    assert_eq!(report.items[1].images[0].problem, Substitute::Missing);
    // Opening the same package again reuses the image and never replaces
    // the first schedule file.
    let again = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(again.reused, ["Sunrise.png"]);
    assert_eq!(
        again.schedule,
        target
            .profile
            .join("Schedules")
            .join("Sunday Service (2).selaschedule")
    );
}

#[test]
fn an_image_name_taken_by_other_bytes_is_never_replaced() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let (file, sunrise, _) = sunday(&source);
    let package = source.profile.join("p.selapackage");
    export(&source, &file, &package);
    // Differs only in case: the same file on Windows and macOS volumes.
    let theirs = png([1, 1, 1]);
    put_image(&target.profile, "SUNRISE.png", &theirs);
    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(
        imported.renamed,
        [("Sunrise.png".to_owned(), "Sunrise (2).png".to_owned())]
    );
    let dir = images::images_dir(&target.profile);
    assert_eq!(fs::read(dir.join("SUNRISE.png")).unwrap(), theirs);
    let opened = schedule_file::read(&imported.schedule).unwrap();
    let renamed = ImageRef {
        name: "Sunrise (2).png".into(),
        sha256: sunrise.sha256,
    };
    assert!(
        image_refs(&opened).contains(&renamed),
        "references follow the new name"
    );
    assert!(!image_refs(&opened).contains(&sunrise));
    assert_eq!(imported.not_included, ["Gone.png"]);
}

#[test]
fn exporting_without_images_lists_them_and_a_relink_repairs_after_import() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let (file, sunrise, _) = sunday(&source);
    let package = source.profile.join("p.selapackage");
    let summary = export_schedule(
        &source.profile,
        &file,
        &package,
        &Fonts::new(),
        ExportOptions {
            embed_images: false,
            embed_videos: false,
        },
        &no(),
    )
    .unwrap();
    assert!(summary.embedded.is_empty());
    assert_eq!(summary.listed_only, ["Sunrise.png", "Gone.png"]);
    assert!(
        summary.fonts.iter().all(|f| f.installed.is_none()),
        "fonts not scanned"
    );
    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(imported.not_included, ["Sunrise.png", "Gone.png"]);
    assert!(
        !images::images_dir(&target.profile)
            .join("Sunrise.png")
            .exists()
    );
    // Locate… with the original file restores it under the pinned name.
    let original = source.profile.join("Resources/Images/Sunrise.png");
    assert_eq!(
        images::relink(&target.profile, &sunrise, &original, &no()),
        Ok(images::Relinked::Restored)
    );
    assert_eq!(
        images::content_hash(&target.profile, "Sunrise.png"),
        Ok(sunrise.sha256)
    );
}

/// Rebuilds `package` at `out` with `change` applied to each entry's bytes
/// (`None` drops the entry).
/// Maps an entry's name and bytes to its new bytes (`None` drops it).
type Change<'a> = &'a dyn Fn(&str, Vec<u8>) -> Option<Vec<u8>>;

fn rewrite(package: &Path, out: &Path, change: Change) {
    let mut archive = Archive::open(File::open(package).unwrap(), PROFILE_LIMITS).unwrap();
    let mut writer = Writer::new(File::create(out).unwrap());
    for i in 0..archive.entries().len() {
        let name = archive.entries()[i].name.clone();
        let (bytes, _) = archive.read(i, &|| false).unwrap();
        if let Some(bytes) = change(&name, bytes) {
            writer.add_bytes(&name, false, &bytes).unwrap();
        }
    }
    writer.finish().unwrap();
}

fn edit_manifest(bytes: Vec<u8>, edit: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    edit(&mut value);
    serde_json::to_vec(&value).unwrap()
}

fn exported() -> (Machine, PathBuf) {
    let source = machine(&["a"]);
    let (file, _, _) = sunday(&source);
    let package = source.profile.join("p.selapackage");
    export(&source, &file, &package);
    (source, package)
}

#[test]
fn tampered_or_inconsistent_packages_change_nothing() {
    let (source, package) = exported();
    let target = machine(&["b"]);
    put_image(&target.profile, "Mine.png", &png([5, 5, 5]));
    let before = snapshot(&target.profile);
    let bad = source.profile.join("bad.selapackage");
    let try_import = |change: Change| {
        rewrite(&package, &bad, change);
        let result = import_schedule(&target.profile, &bad, &no());
        assert_eq!(snapshot(&target.profile), before, "{result:?}");
        result
    };
    // Image bytes that do not match the manifest's SHA-256.
    let flipped = try_import(&|name, mut bytes| {
        if name.starts_with("images/") {
            let last = bytes.len() - 1;
            bytes[last] ^= 0xff;
        }
        Some(bytes)
    });
    assert!(matches!(flipped, Err(Error::Damaged(_))), "{flipped:?}");
    // A file the manifest does not list.
    let extra = try_import(&|name, bytes| {
        Some(if name == manifest::NAME {
            edit_manifest(bytes, |v| {
                v["files"].as_array_mut().unwrap().pop();
                v["images"][0]["embedded"] = false.into();
            })
        } else {
            bytes
        })
    });
    assert!(matches!(extra, Err(Error::Damaged(_))), "{extra:?}");
    // A listed file that is missing.
    let missing = try_import(&|name, bytes| (!name.starts_with("images/")).then_some(bytes));
    assert!(matches!(missing, Err(Error::Damaged(_))), "{missing:?}");
    // A size the manifest disagrees with.
    let size = try_import(&|name, bytes| {
        Some(if name == manifest::NAME {
            edit_manifest(bytes, |v| v["files"][0]["size"] = 1.into())
        } else {
            bytes
        })
    });
    assert!(matches!(size, Err(Error::Damaged(_))), "{size:?}");
    // A manifest that is not JSON, or from a newer Sela.
    let junk = try_import(&|name, bytes| {
        Some(if name == manifest::NAME {
            b"{".to_vec()
        } else {
            bytes
        })
    });
    assert!(matches!(junk, Err(Error::Damaged(_))), "{junk:?}");
    let newer = try_import(&|name, bytes| {
        Some(if name == manifest::NAME {
            edit_manifest(bytes, |v| v["version"] = 7.into())
        } else {
            bytes
        })
    });
    assert_eq!(newer, Err(Error::NewerFormat(7)));
    // No manifest at all.
    let none = try_import(&|name, bytes| (name != manifest::NAME).then_some(bytes));
    assert_eq!(none, Err(Error::NotBundle));
    // A schedule changed after the manifest was written.
    let schedule = try_import(&|name, mut bytes| {
        if name == manifest::SCHEDULE_PATH {
            bytes.push(b' ');
        }
        Some(bytes)
    });
    assert!(matches!(schedule, Err(Error::Damaged(_))), "{schedule:?}");
    // An embedded "image" that is not an image, consistently hashed.
    let text = b"not an image".to_vec();
    let digest = hex_sha(&text);
    let fake = try_import(&|name, bytes| {
        Some(match name {
            manifest::NAME => edit_manifest(bytes, |v| {
                v["files"][1]["sha256"] = digest.clone().into();
                v["files"][1]["size"] = text.len().into();
                v["images"][0]["sha256"] = digest.clone().into();
            }),
            n if n.starts_with("images/") => text.clone(),
            _ => bytes,
        })
    });
    assert!(matches!(fake, Err(Error::Image(_, _))), "{fake:?}");
    // Not a bundle at all.
    fs::write(&bad, b"plain text, not a ZIP archive").unwrap();
    assert_eq!(
        import_schedule(&target.profile, &bad, &no()),
        Err(Error::NotBundle)
    );
    assert_eq!(snapshot(&target.profile), before);
}

#[test]
fn hostile_archives_never_write_outside_the_profile() {
    let target = machine(&["b"]);
    let outside = target.profile.parent().unwrap().join("evil.png");
    let image = png([3, 3, 3]);
    let digest = hex_sha(&image);
    let schedule = schedule_file::encode(&ScheduleFile {
        title: "x".into(),
        items: vec![item(1, song("A", None, None))],
        scripture: Vec::new(),
    })
    .unwrap();
    let manifest = |path: &str| {
        serde_json::json!({
            "format": "sela-bundle", "version": 1, "kind": "schedule",
            "generator": "x", "title": "x",
            "files": [
                {"path": "schedule.selaschedule", "size": schedule.len(),
                 "sha256": hex_sha(&schedule), "role": "schedule"},
                {"path": path, "size": image.len(), "sha256": digest, "role": "image"},
            ],
            "images": [{"name": "evil.png", "sha256": digest, "embedded": true}],
        })
        .to_string()
    };
    let bad = target.profile.parent().unwrap().join("bad.selapackage");
    for path in [
        "../evil.png",
        "images/../../evil.png",
        "/tmp/evil.png",
        "images\\..\\evil.png",
    ] {
        let bytes = build(
            &[
                raw("schedule.selaschedule", &schedule),
                raw(path, &image),
                raw("manifest.json", manifest(path).as_bytes()),
            ],
            &[],
        );
        fs::write(&bad, bytes).unwrap();
        let result = import_schedule(&target.profile, &bad, &no());
        assert!(
            matches!(result, Err(Error::Unsafe(_))),
            "{path}: {result:?}"
        );
        assert!(!outside.exists());
        assert!(tree(&target.profile).is_empty());
    }
    // A deflated schedule entry that inflates past its declared size.
    let mut bomb = deflated("schedule.selaschedule", &vec![b' '; 4 * 1024 * 1024]);
    bomb.size = schedule.len() as u32;
    let bytes = build(
        &[
            bomb,
            raw("images/evil.png", &image),
            raw("manifest.json", manifest("images/evil.png").as_bytes()),
        ],
        &[],
    );
    fs::write(&bad, bytes).unwrap();
    let result = import_schedule(&target.profile, &bad, &no());
    assert_eq!(result, Err(Error::TooLarge("schedule.selaschedule".into())));
    assert!(tree(&target.profile).is_empty());
}

#[test]
fn exports_replace_atomically_and_a_cancelled_export_leaves_the_old_file() {
    let source = machine(&["a"]);
    let (file, _, _) = sunday(&source);
    let package = source.profile.join("p.selapackage");
    fs::write(&package, b"previous").unwrap();
    let cancel = AtomicBool::new(true);
    assert_eq!(
        export_schedule(
            &source.profile,
            &file,
            &package,
            &Fonts::new(),
            ExportOptions::default(),
            &cancel
        ),
        Err(Error::Cancelled)
    );
    assert_eq!(fs::read(&package).unwrap(), b"previous");
    assert!(!tree(&source.profile).iter().any(|p| p.contains(".partial")));
    export(&source, &file, &package);
    assert!(inspect(&package).is_ok());
    let empty = ScheduleFile {
        title: "Empty".into(),
        items: Vec::new(),
        scripture: vec![verses("RESTRICTED", false, 0)],
    };
    assert_eq!(
        export_schedule(
            &source.profile,
            &empty,
            &package,
            &Fonts::new(),
            ExportOptions::default(),
            &no()
        ),
        Err(Error::Empty)
    );
    assert!(inspect(&package).is_ok(), "the earlier export is kept");
}

// ---------------------------------------------------------------------------
// Profile backups.

fn profile_with_library(machine: &Machine) -> (Version, Song) {
    let mut repository = Repository::open(&machine.profile.join("library.sqlite")).unwrap();
    let song = song("Library Song", None, Some("Synthetic Serif"));
    let version = repository.save_song(None, song.clone()).unwrap();
    drop(repository);
    (version, song)
}

fn full_profile(machine: &Machine) -> (Version, Song) {
    let saved = profile_with_library(machine);
    let profile = &machine.profile;
    put_image(profile, "Logo.png", &png([10, 20, 30]));
    put_image(profile, "Back.jpg.png", &png([40, 50, 60]));
    fs::write(profile.join(images::LOGO_FILE), "Logo.png\n").unwrap();
    let schedules = profile.join("Schedules").join("Evening");
    fs::create_dir_all(&schedules).unwrap();
    let doc = schedule_file::encode(&ScheduleFile {
        title: "Vespers".into(),
        items: vec![item(1, song("A", None, None))],
        scripture: Vec::new(),
    })
    .unwrap();
    fs::write(schedules.join("Vespers.selaschedule"), &doc).unwrap();
    fs::write(
        profile.join("Schedules").join("notes.txt"),
        b"not a schedule",
    )
    .unwrap();
    let scripture = profile.join("Scripture");
    fs::create_dir_all(&scripture).unwrap();
    fs::write(scripture.join("KJV.selabible"), b"bundled, rebuilt by Sela").unwrap();
    fs::write(
        scripture.join("USER.selabible"),
        b"imported translation bytes",
    )
    .unwrap();
    let recovery = profile.join("Recovery");
    fs::create_dir_all(&recovery).unwrap();
    fs::write(recovery.join("autosave-1.json"), b"transient").unwrap();
    fs::write(profile.join("sela.lock"), b"").unwrap();
    let mut settings = settings::Settings {
        language: crate::i18n::Language::Indonesian,
        ..settings::Settings::default()
    };
    settings.remember_recent(PathBuf::from("/elsewhere/Other.selaschedule"));
    settings.remember_recent(schedules.join("Vespers.selaschedule"));
    fs::write(settings::path_in(profile), settings::render(&settings)).unwrap();
    saved
}

#[test]
fn a_profile_backup_restores_into_a_new_folder_on_another_machine() {
    let source = machine(&["home", "ana", ".local", "share", "sela"]);
    let (version, song) = full_profile(&source);
    let backup = source.profile.parent().unwrap().join("Ana.selabackup");
    let summary = backup_profile(&source.profile, &backup, &no()).unwrap();
    assert_eq!(summary.library_schema, storage::newest_schema());
    assert_eq!(
        summary.recent_dropped, 1,
        "the schedule outside the profile"
    );
    assert_eq!(
        summary.skipped,
        [("Schedules/notes.txt".to_owned(), Skip::Unusable)]
    );
    let listed: Vec<String> = inspect(&backup)
        .unwrap()
        .files
        .iter()
        .map(|f| f.path.clone())
        .collect();
    assert_eq!(
        listed,
        [
            "library.sqlite",
            "settings.txt",
            "logo.txt",
            "Resources/Images/Back.jpg.png",
            "Resources/Images/Logo.png",
            "Schedules/Evening/Vespers.selaschedule",
            "Scripture/USER.selabible",
        ],
        "no lock, autosave or bundled translation"
    );
    assert_eq!(summary.files, listed.len());

    let target = machine(&["E", "Restored"]);
    let destination = target.profile.join("Ana profile");
    let restored = restore_profile(&backup, &destination, &no()).unwrap();
    assert_eq!(restored.files, listed.len());
    assert!(!restored.settings_skipped);
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(tree(&destination), sorted);
    let repository = Repository::open(&library_in(&destination)).unwrap();
    assert_eq!(repository.song(version).unwrap(), song);
    drop(repository);
    for rel in [
        "Resources/Images/Logo.png",
        "logo.txt",
        "Scripture/USER.selabible",
        "Schedules/Evening/Vespers.selaschedule",
    ] {
        assert_eq!(
            fs::read(under(&destination, rel)).unwrap(),
            fs::read(under(&source.profile, rel)).unwrap(),
            "{rel}"
        );
    }
    let loaded =
        settings::parse(&fs::read_to_string(settings::path_in(&destination)).unwrap()).unwrap();
    assert_eq!(loaded.language, crate::i18n::Language::Indonesian);
    assert_eq!(
        loaded.recent_schedules,
        [destination
            .join("Schedules")
            .join("Evening")
            .join("Vespers.selaschedule")],
        "recent schedules follow the profile to its new place"
    );
    assert!(
        fs::read_dir(&target.profile).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".sela-")),
        "no staging folder is left"
    );
}

#[cfg(unix)]
#[test]
fn backups_never_follow_links_out_of_the_profile() {
    let source = machine(&["p"]);
    profile_with_library(&source);
    let secret = source.profile.parent().unwrap().join("secret.png");
    fs::write(&secret, png([1, 2, 3])).unwrap();
    let images = images::images_dir(&source.profile);
    fs::create_dir_all(&images).unwrap();
    std::os::unix::fs::symlink(&secret, images.join("Link.png")).unwrap();
    let outside = source.profile.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("Private.selaschedule"), b"{}").unwrap();
    fs::create_dir_all(source.profile.join("Schedules")).unwrap();
    std::os::unix::fs::symlink(&outside, source.profile.join("Schedules").join("Linked")).unwrap();
    let backup = source.profile.parent().unwrap().join("b.selabackup");
    let summary = backup_profile(&source.profile, &backup, &no()).unwrap();
    assert_eq!(
        summary.skipped,
        [
            ("Schedules/Linked".to_owned(), Skip::Link),
            ("Resources/Images/Link.png".to_owned(), Skip::Link),
        ]
    );
    let paths: Vec<String> = inspect(&backup)
        .unwrap()
        .files
        .into_iter()
        .map(|f| f.path)
        .collect();
    assert_eq!(paths, ["library.sqlite"]);
}

#[test]
fn restore_never_writes_into_an_existing_place() {
    let source = machine(&["p"]);
    full_profile(&source);
    let backup = source.profile.parent().unwrap().join("b.selabackup");
    backup_profile(&source.profile, &backup, &no()).unwrap();
    let target = machine(&["t"]);
    let existing = target.profile.join("Existing");
    fs::create_dir_all(&existing).unwrap();
    fs::write(existing.join("library.sqlite"), b"their data").unwrap();
    assert_eq!(
        restore_profile(&backup, &existing, &no()),
        Err(Error::DestinationExists)
    );
    let empty = target.profile.join("Empty");
    fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        restore_profile(&backup, &empty, &no()),
        Err(Error::DestinationExists)
    );
    let file = target.profile.join("file");
    fs::write(&file, b"keep").unwrap();
    assert_eq!(
        restore_profile(&backup, &file, &no()),
        Err(Error::DestinationExists)
    );
    assert_eq!(
        fs::read(existing.join("library.sqlite")).unwrap(),
        b"their data"
    );
    assert_eq!(fs::read(&file).unwrap(), b"keep");
    assert_eq!(
        tree(&target.profile),
        ["Existing/library.sqlite", "file"],
        "nothing else appeared"
    );
    // Wrong kind both ways.
    let (_package_source, package) = exported();
    assert_eq!(
        restore_profile(&package, &target.profile.join("New"), &no()),
        Err(Error::WrongKind(Kind::Schedule))
    );
    assert_eq!(
        import_schedule(&target.profile, &backup, &no()),
        Err(Error::WrongKind(Kind::Profile))
    );
    assert!(!target.profile.join("New").exists());
}

#[test]
fn a_damaged_or_newer_backup_restores_nothing() {
    let source = machine(&["p"]);
    full_profile(&source);
    let backup = source.profile.parent().unwrap().join("b.selabackup");
    backup_profile(&source.profile, &backup, &no()).unwrap();
    let target = machine(&["t"]);
    let bad = source.profile.parent().unwrap().join("bad.selabackup");
    let attempt = |change: Change| {
        rewrite(&backup, &bad, change);
        let destination = target.profile.join("R");
        let result = restore_profile(&bad, &destination, &no());
        assert!(!destination.exists(), "{result:?}");
        assert!(
            tree(&target.profile).is_empty(),
            "no staging left: {result:?}"
        );
        result
    };
    // A library that is not a Sela library, with a matching SHA-256.
    let junk = b"SQLite format 3\0 but not really a database".to_vec();
    let junk_sha = hex_sha(&junk);
    let library = attempt(&|name, bytes| match name {
        manifest::LIBRARY_PATH => Some(junk.clone()),
        manifest::NAME => Some(edit_manifest(bytes, |v| {
            v["files"][0]["sha256"] = junk_sha.clone().into();
            v["files"][0]["size"] = junk.len().into();
        })),
        _ => Some(bytes),
    });
    assert!(matches!(library, Err(Error::Library(_))), "{library:?}");
    // A schedule file whose bytes changed after the manifest.
    let changed = attempt(&|name, mut bytes| {
        if name.starts_with("Schedules/") {
            bytes.push(b' ');
        }
        Some(bytes)
    });
    assert!(matches!(changed, Err(Error::Damaged(_))), "{changed:?}");
    // A library schema this Sela does not know yet.
    let newest = storage::newest_schema();
    let newer = attempt(&|name, bytes| {
        Some(if name == manifest::NAME {
            edit_manifest(bytes, |v| v["library_schema"] = (newest + 1).into())
        } else {
            bytes
        })
    });
    assert_eq!(newer, Err(Error::NewerLibrary(newest + 1)));
    // A path outside the profile layout.
    let stray = attempt(&|name, bytes| {
        Some(if name == manifest::NAME {
            edit_manifest(bytes, |v| v["files"][2]["path"] = "../logo.txt".into())
        } else {
            bytes
        })
    });
    assert!(matches!(stray, Err(Error::Unsafe(_))), "{stray:?}");
    // Cancelled.
    let cancelled = restore_profile(&backup, &target.profile.join("C"), &AtomicBool::new(true));
    assert_eq!(cancelled, Err(Error::Cancelled));
    assert!(tree(&target.profile).is_empty());
}

/// Spawns this test binary to abort the restore part-way: no destructor
/// runs, as after a crash or power cut during a restore.
#[test]
fn an_interrupted_restore_never_damages_existing_data() {
    const CHILD: &str = "SELA_ABORT_RESTORE_DIR";
    if let Some(dir) = std::env::var_os(CHILD) {
        let dir = Path::new(&dir);
        restore_profile(
            &dir.join("b.selabackup"),
            &dir.join("target").join("R"),
            &no(),
        )
        .unwrap();
        panic!("the abort hook did not run");
    }
    let source = machine(&["p"]);
    full_profile(&source);
    let root = source.profile.parent().unwrap();
    let backup = root.join("b.selabackup");
    backup_profile(&source.profile, &backup, &no()).unwrap();
    let target = root.join("target");
    fs::create_dir_all(target.join("Other profile")).unwrap();
    fs::write(
        target.join("Other profile").join("library.sqlite"),
        b"keep me",
    )
    .unwrap();
    let backup_before = fs::read(&backup).unwrap();
    let source_before = snapshot(&source.profile);
    for after in ["1", "4"] {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "bundle::tests::an_interrupted_restore_never_damages_existing_data",
            ])
            .env(CHILD, root)
            .env("SELA_ABORT_RESTORE_AFTER", after)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            assert_eq!(status.signal(), Some(6), "aborted, not failed");
        }
        assert!(!target.join("R").exists(), "a half restore never appears");
        assert_eq!(
            fs::read(target.join("Other profile").join("library.sqlite")).unwrap(),
            b"keep me"
        );
    }
    assert_eq!(fs::read(&backup).unwrap(), backup_before);
    assert_eq!(snapshot(&source.profile), source_before);
    let leftovers: Vec<String> = fs::read_dir(&target)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n != "Other profile")
        .collect();
    assert_eq!(leftovers.len(), 2, "{leftovers:?}");
    assert!(leftovers.iter().all(|n| n.starts_with(".sela-restore-")));
    // The next restore works beside the leftovers.
    restore_profile(&backup, &target.join("R"), &no()).unwrap();
    assert!(library_in(&target.join("R")).is_file());
}

#[test]
fn a_backup_needs_a_library_and_a_cancelled_backup_publishes_nothing() {
    let empty = machine(&["p"]);
    let destination = empty.profile.join("b.selabackup");
    assert_eq!(
        backup_profile(&empty.profile, &destination, &no()),
        Err(Error::Library(storage::Error::Missing))
    );
    let source = machine(&["q"]);
    full_profile(&source);
    let destination = source.profile.parent().unwrap().join("b.selabackup");
    fs::write(&destination, b"older backup").unwrap();
    assert_eq!(
        backup_profile(&source.profile, &destination, &AtomicBool::new(true)),
        Err(Error::Cancelled)
    );
    assert_eq!(fs::read(&destination).unwrap(), b"older backup");
    let parent = source.profile.parent().unwrap();
    assert!(
        fs::read_dir(parent).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".sela-")),
        "no temporary file or staging folder is left"
    );
}

#[test]
fn the_worker_runs_one_job_at_a_time_and_replies() {
    let source = machine(&["p"]);
    let (file, _, _) = sunday(&source);
    static FONTS: std::sync::OnceLock<Fonts> = std::sync::OnceLock::new();
    let mut worker =
        Worker::start_with(source.profile.clone(), FONTS.get_or_init(Fonts::new)).unwrap();
    let package = source.profile.join("w.selapackage");
    assert!(worker.submit(Job::ExportSchedule {
        file: Box::new(file),
        destination: package.clone(),
        options: ExportOptions::default(),
    }));
    let busy = worker.submit(Job::ImportSchedule {
        package: package.clone(),
    });
    let wait = |worker: &mut Worker| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            if let Some(done) = worker.poll() {
                return done;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    match wait(&mut worker) {
        Done::Exported(path, Ok(summary)) => {
            assert_eq!(path, package);
            assert_eq!(summary.embedded, ["Sunrise.png"]);
        }
        other => panic!("{other:?}"),
    }
    if busy {
        // Accepted only when the export had already finished.
        assert!(matches!(wait(&mut worker), Done::Imported(_, Ok(_))));
    }
    assert!(!worker.busy());
}

#[test]
fn file_stems_are_portable() {
    assert_eq!(file_stem("Sunday: 9am / Main?"), "Sunday_ 9am _ Main_");
    assert_eq!(file_stem("  ...  "), "Schedule");
    assert_eq!(file_stem("CON"), "Schedule");
    assert_eq!(file_stem(""), "Schedule");
    assert_eq!(
        with_extension(Path::new("a/b"), "selapackage"),
        Path::new("a/b.selapackage")
    );
    assert_eq!(
        with_extension(Path::new("a/b.SELAPACKAGE"), "selapackage"),
        Path::new("a/b.SELAPACKAGE")
    );
    assert!(is_bundle(Path::new("x.SelaBackup")) && !is_bundle(Path::new("x.selaschedule")));
}

/// Polls `worker` until it replies (bounded).
fn wait_done(worker: &mut Worker) -> Done {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Some(done) = worker.poll() {
            return done;
        }
        assert!(std::time::Instant::now() < deadline, "bounded wait");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

static TEST_FONTS: std::sync::OnceLock<Fonts> = std::sync::OnceLock::new();

#[cfg(unix)]
#[test]
fn a_named_pipe_given_a_bundle_name_is_refused_without_waiting() {
    let target = machine(&["p"]);
    let dir = tempfile::tempdir().unwrap();
    for name in ["x.selapackage", "x.selabackup"] {
        let fifo = dir.path().join(name);
        let made = std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap();
        assert!(made.success());
        let (tx, rx) = std::sync::mpsc::channel();
        let (profile, picked) = (target.profile.clone(), fifo.clone());
        let restored = dir.path().join("restored");
        std::thread::spawn(move || {
            let _ = tx.send((
                import_schedule(&profile, &picked, &no()),
                restore_profile(&picked, &restored, &no()),
                inspect(&picked),
            ));
        });
        let result = rx.recv_timeout(std::time::Duration::from_secs(10));
        if result.is_err() {
            // Release the blocked open so the thread ends, then fail.
            let _ = fs::OpenOptions::new().write(true).open(&fifo);
            panic!("opening the pipe {name} waited for a writer");
        }
        let (import, restore, inspected) = result.unwrap();
        assert_eq!(import.unwrap_err(), Error::NotBundle, "{name}");
        assert_eq!(restore.unwrap_err(), Error::NotBundle, "{name}");
        assert_eq!(inspected.unwrap_err(), Error::NotBundle, "{name}");
        assert!(!dir.path().join("restored").exists());
        assert!(!target.profile.join("Schedules").exists());
    }
}

#[test]
fn a_panicking_job_replies_failed_and_the_worker_takes_the_next() {
    let source = machine(&["p"]);
    let (file, _, _) = sunday(&source);
    let panics = Arc::new(AtomicBool::new(true));
    let hook: Hook = {
        let panics = panics.clone();
        Arc::new(move |stage| {
            if stage == Stage::Before && panics.swap(false, Ordering::AcqRel) {
                panic!("a bug inside a bundle job");
            }
        })
    };
    let mut worker = Worker::start_hooked(
        source.profile.clone(),
        TEST_FONTS.get_or_init(Fonts::new),
        Some(hook),
    )
    .unwrap();
    let package = source.profile.parent().unwrap().join("w.selapackage");
    let export = |file: &ScheduleFile| Job::ExportSchedule {
        file: Box::new(file.clone()),
        destination: package.clone(),
        options: ExportOptions::default(),
    };
    assert!(worker.submit(export(&file)));
    match wait_done(&mut worker) {
        Done::Exported(path, Err(Error::Internal)) => assert_eq!(path, package),
        other => panic!("{other:?}"),
    }
    assert!(!worker.busy(), "the panicked job is over");
    assert!(!package.exists());
    // The next job runs on the same worker.
    assert!(worker.submit(export(&file)));
    assert!(matches!(wait_done(&mut worker), Done::Exported(_, Ok(_))));
    assert!(inspect(&package).is_ok());
}

/// Names in `dir` that a bundle job uses for its unfinished work.
fn unfinished(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with(".sela-"))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_job_panicking_mid_write_leaves_no_temp_file_or_staging_folder() {
    let source = machine(&["p"]);
    let (file, _, _) = sunday(&source);
    full_profile(&source);
    let out = tempfile::tempdir().unwrap();
    let watched = out.path().to_path_buf();
    // Armed: panic at the first cancellation check that finds the job's
    // temporary file or staging folder in `out` (so mid-write).
    let armed = Arc::new(AtomicBool::new(false));
    let hook: Hook = {
        let armed = armed.clone();
        Arc::new(move |stage| {
            if stage == Stage::Check
                && armed.load(Ordering::Acquire)
                && !unfinished(&watched).is_empty()
                && armed.swap(false, Ordering::AcqRel)
            {
                panic!("a bug in the middle of a bundle job");
            }
        })
    };
    let mut worker = Worker::start_hooked(
        source.profile.clone(),
        TEST_FONTS.get_or_init(Fonts::new),
        Some(hook),
    )
    .unwrap();
    let package = out.path().join("w.selapackage");
    let backup = out.path().join("b.selabackup");
    let restored = out.path().join("restored");
    type MakeJob<'a> = Box<dyn Fn() -> Job + 'a>;
    let jobs: [(&str, &Path, MakeJob); 3] = [
        (
            "export",
            &package,
            Box::new(|| Job::ExportSchedule {
                file: Box::new(file.clone()),
                destination: package.clone(),
                options: ExportOptions::default(),
            }),
        ),
        (
            "backup",
            &backup,
            Box::new(|| Job::BackupProfile {
                destination: backup.clone(),
            }),
        ),
        (
            "restore",
            &restored,
            Box::new(|| Job::RestoreProfile {
                backup: backup.clone(),
                destination: restored.clone(),
                registry: None,
            }),
        ),
    ];
    for (name, destination, job) in &jobs {
        armed.store(true, Ordering::Release);
        assert!(worker.submit(job()), "{name}");
        let failed = match wait_done(&mut worker) {
            Done::Exported(_, result) => result.map(drop),
            Done::BackedUp(_, result) => result.map(drop),
            Done::Restored(_, result) => result.map(drop),
            other => panic!("{name}: {other:?}"),
        };
        assert!(
            !armed.load(Ordering::Acquire),
            "{name}: no check ran while unfinished work existed"
        );
        assert_eq!(failed, Err(Error::Internal), "{name}");
        assert_eq!(unfinished(out.path()), Vec::<String>::new(), "{name}");
        assert!(!destination.exists(), "{name}");
        // The same job then succeeds on the same worker.
        assert!(worker.submit(job()), "{name}");
        let done = wait_done(&mut worker);
        assert!(
            matches!(
                &done,
                Done::Exported(_, Ok(_)) | Done::BackedUp(_, Ok(_)) | Done::Restored(_, Ok(_))
            ),
            "{name}: {done:?}"
        );
        assert!(destination.exists(), "{name}");
        assert_eq!(unfinished(out.path()), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn a_polled_reply_is_never_followed_by_a_stale_busy() {
    let source = machine(&["p"]);
    let mut worker =
        Worker::start_with(source.profile.clone(), TEST_FONTS.get_or_init(Fonts::new)).unwrap();
    let missing = source.profile.join("missing.selapackage");
    // A job that fails at once, so the reply races the poll many times.
    for round in 0..2000 {
        assert!(
            worker.submit(Job::ImportSchedule {
                package: missing.clone(),
            }),
            "round {round}: the polled reply left the worker busy"
        );
        let done = loop {
            if let Some(done) = worker.poll() {
                break done;
            }
            std::hint::spin_loop();
        };
        assert!(!worker.busy(), "round {round}");
        assert!(matches!(done, Done::Imported(_, Err(_))), "{done:?}");
    }
}

/// The process umask (Linux reports it in /proc/self/status).
#[cfg(target_os = "linux")]
fn umask() -> u32 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|l| l.starts_with("Umask:")).unwrap();
    u32::from_str_radix(line["Umask:".len()..].trim(), 8).unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn a_standalone_schedule_is_readable_as_the_umask_allows_and_a_backup_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let source = machine(&["p"]);
    let (file, _, _) = sunday(&source);
    full_profile(&source);
    let out = source.profile.parent().unwrap();
    let package = out.join("Shared.selapackage");
    export(&source, &file, &package);
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&package), 0o666 & !umask());
    let backup = out.join("Private.selabackup");
    backup_profile(&source.profile, &backup, &no()).unwrap();
    assert_eq!(mode(&backup), 0o600);
}
// ---------------------------------------------------------------------------
// Videos in bundles.

#[test]
fn manifests_with_videos_need_version_2_and_validate_against_the_files() {
    let mut original = sample_manifest();
    original.files.push(manifest::FileRecord {
        path: "videos/Clip.mp4".into(),
        size: 100,
        sha256: [5; 32],
        role: Role::Video,
    });
    original.videos.push(manifest::VideoRecord {
        name: "Clip.mp4".into(),
        bytes: 100,
        fingerprint: [6; 32],
        embedded: true,
    });
    let encoded = manifest::encode(&original);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&encoded).unwrap()["version"],
        2,
        "a bundle with videos needs a reader that knows them"
    );
    assert_eq!(manifest::decode(&encoded).unwrap(), original);
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&manifest::encode(&sample_manifest())).unwrap()
            ["version"],
        1,
        "a video-less bundle stays readable by an older Sela"
    );

    let decode = |value: serde_json::Value| manifest::decode(&serde_json::to_vec(&value).unwrap());
    // An embedded video record no file carries.
    let mut unlisted = manifest_value(&original);
    unlisted["videos"][0]["embedded"] = false.into();
    assert!(matches!(decode(unlisted), Err(ManifestError::Path(_))));
    // A video file no record describes.
    let mut orphan = manifest_value(&original);
    orphan["videos"] = serde_json::json!([]);
    assert!(matches!(decode(orphan), Err(ManifestError::Path(_))));
    // The record's length is the file's length.
    let mut size = manifest_value(&original);
    size["videos"][0]["bytes"] = 99.into();
    assert!(matches!(decode(size), Err(ManifestError::Path(_))));
    // A video entry of a schedule bundle belongs under videos/.
    let mut place = manifest_value(&original);
    place["files"][2]["path"] = "Resources/Videos/Clip.mp4".into();
    assert!(matches!(decode(place), Err(ManifestError::Path(_))));
    // A bad fingerprint is malformed.
    let mut print = manifest_value(&original);
    print["videos"][0]["fingerprint"] = "abc".into();
    assert!(matches!(decode(print), Err(ManifestError::Malformed(_))));
    // No duplicate video records.
    let mut duplicate = manifest_value(&original);
    let one = duplicate["videos"][0].clone();
    duplicate["videos"] = serde_json::json!([one.clone(), one]);
    assert!(matches!(
        decode(duplicate),
        Err(ManifestError::Duplicate(_))
    ));

    // Where videos are allowed, per bundle kind.
    assert!(manifest::allowed(
        Kind::Schedule,
        Role::Video,
        "videos/Clip.mp4"
    ));
    assert!(!manifest::allowed(
        Kind::Schedule,
        Role::Video,
        "Resources/Videos/Clip.mp4"
    ));
    assert!(!manifest::allowed(
        Kind::Schedule,
        Role::Video,
        "videos/Clip.txt"
    ));
    assert!(manifest::allowed(
        Kind::Profile,
        Role::Video,
        "Resources/Videos/Clip.mp4"
    ));
    assert!(!manifest::allowed(
        Kind::Profile,
        Role::Video,
        "videos/Clip.mp4"
    ));
}

#[test]
fn a_standalone_schedule_carries_its_videos_and_import_restores_them() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let (file, motion, backdrop) = video_service(&source);
    let package = source.profile.join("v.selapackage");
    let summary = export(&source, &file, &package);
    assert_eq!(summary.videos_embedded, ["Motion.mp4", "Backdrop.mp4"]);
    assert!(summary.videos_not_embedded.is_empty());
    assert!(summary.videos_listed_only.is_empty());
    let inspected = inspect(&package).unwrap();
    let roles: Vec<(&str, Role)> = inspected
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.role))
        .collect();
    assert!(roles.contains(&("videos/Motion.mp4", Role::Video)));
    assert!(roles.contains(&("videos/Backdrop.mp4", Role::Video)));
    assert!(inspected.videos.iter().all(|v| v.embedded));
    assert_eq!(inspected.videos.len(), 2);

    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(imported.videos_added, ["Motion.mp4", "Backdrop.mp4"]);
    assert!(imported.videos_reused.is_empty() && imported.videos_renamed.is_empty());
    assert!(imported.videos_not_included.is_empty());
    // The stored videos verify against the original pins.
    assert!(videos::verify(&target.profile, &motion).is_ok());
    assert!(videos::verify(&target.profile, &backdrop).is_ok());
    // The imported schedule still pins both videos, by their own name.
    let written = schedule_file::decode(&fs::read(&imported.schedule).unwrap()).unwrap();
    let pins = video_refs(&written);
    assert_eq!(pins, [motion, backdrop]);
    // No temporary file is left in the Videos folder.
    assert!(
        tree(&videos::videos_dir(&target.profile))
            .iter()
            .all(|p| !p.starts_with('.'))
    );
}

#[test]
fn an_import_never_replaces_a_different_video_and_reuses_an_identical_one() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let (file, motion, _) = video_service(&source);
    let package = source.profile.join("v.selapackage");
    export(&source, &file, &package);
    // The receiver has a different "Motion.mp4" and the same "Backdrop.mp4".
    put_video(&target.profile, "Motion.mp4", &clip(0x11, 60_000));
    fs::write(
        videos::videos_dir(&target.profile).join("Backdrop.mp4"),
        clip(0xa5, 120_000),
    )
    .unwrap();

    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert!(
        imported.videos_added.is_empty(),
        "a renamed copy is reported under videos_renamed, not added"
    );
    assert_eq!(imported.videos_reused, ["Backdrop.mp4"]);
    assert_eq!(
        imported.videos_renamed,
        [("Motion.mp4".to_owned(), "Motion (2).mp4".to_owned())]
    );
    assert!(imported.videos_not_included.is_empty());
    // The different video keeps its name and bytes; the bundle's copy sits
    // beside it, and the imported schedule pins the renamed copy.
    let dir = videos::videos_dir(&target.profile);
    assert_eq!(
        fs::read(dir.join("Motion.mp4")).unwrap(),
        clip(0x11, 60_000)
    );
    assert_eq!(
        fs::read(dir.join("Motion (2).mp4")).unwrap(),
        clip(0x5a, 300_000)
    );
    let written = schedule_file::decode(&fs::read(&imported.schedule).unwrap()).unwrap();
    let pins = video_refs(&written);
    let renamed = pins.iter().find(|p| p.name == "Motion (2).mp4").unwrap();
    assert_eq!(renamed.bytes, motion.bytes);
    assert_eq!(renamed.fingerprint, motion.fingerprint);
    assert!(videos::verify(&target.profile, renamed).is_ok());
    assert!(!pins.iter().any(|p| p.name == "Motion.mp4"));
    assert!(
        tree(&dir).iter().all(|p| !p.starts_with('.')),
        "no temporary file is left"
    );
}

#[test]
fn videos_missing_or_left_out_at_export_are_listed_for_the_receiver() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let (mut file, _, _) = video_service(&source);
    // A third pin that nothing on disk matches.
    let gone = VideoRef {
        name: "Gone.mp4".into(),
        bytes: 42,
        fingerprint: [7; 32],
    };
    file.items[0].song.sections[0].background = Some(Background::video(gone));

    let missing_pkg = source.profile.join("m.selapackage");
    let summary = export(&source, &file, &missing_pkg);
    assert_eq!(summary.videos_embedded, ["Motion.mp4", "Backdrop.mp4"]);
    assert_eq!(
        summary.videos_not_embedded,
        [("Gone.mp4".to_owned(), VideoNotEmbedded::Missing)]
    );
    let imported = import_schedule(&target.profile, &missing_pkg, &no()).unwrap();
    assert_eq!(imported.videos_not_included, ["Gone.mp4"]);

    // With embedding off nothing is checked and every video is only listed.
    let listed_pkg = source.profile.join("l.selapackage");
    let summary = export_schedule(
        &source.profile,
        &file,
        &listed_pkg,
        &Fonts::new(),
        ExportOptions {
            embed_images: true,
            embed_videos: false,
        },
        &no(),
    )
    .unwrap();
    assert_eq!(
        summary.videos_listed_only,
        ["Motion.mp4", "Gone.mp4", "Backdrop.mp4"],
        "first-use order: master, slide, theme snapshot"
    );
    assert!(summary.videos_embedded.is_empty() && summary.videos_not_embedded.is_empty());
    // A bundle that only lists videos carries no video entries, so it stays
    // version 1 and an older Sela keeps reading it.
    let inspected = inspect(&listed_pkg).unwrap();
    assert_eq!(manifest_value(&inspected)["version"], serde_json::json!(1));
    assert!(inspected.videos.iter().all(|v| !v.embedded));
    let target2 = machine(&["c"]);
    let imported = import_schedule(&target2.profile, &listed_pkg, &no()).unwrap();
    assert_eq!(
        imported.videos_not_included,
        ["Motion.mp4", "Gone.mp4", "Backdrop.mp4"]
    );
    assert!(!videos::videos_dir(&target2.profile).exists());
}

#[test]
fn the_package_video_budget_is_a_pure_decision() {
    assert_eq!(package_video_fit(100, 0, 1000, 2000), None);
    assert_eq!(
        package_video_fit(1001, 0, 1000, 2000),
        Some(VideoNotEmbedded::TooLarge)
    );
    assert_eq!(
        package_video_fit(999, 1002, 1000, 2000),
        Some(VideoNotEmbedded::OverBudget)
    );
    assert_eq!(package_video_fit(1000, 1000, 1000, 2000), None);
    assert_eq!(
        package_video_fit(1, u64::MAX - 1, 1000, 2000),
        Some(VideoNotEmbedded::OverBudget),
        "the running total saturates instead of wrapping"
    );
}

#[test]
fn a_video_over_the_bundle_limit_is_listed_not_embedded() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let dir = videos::videos_dir(&source.profile);
    fs::create_dir_all(&dir).unwrap();
    fs::File::create(dir.join("Big.mp4"))
        .unwrap()
        .set_len(MAX_BUNDLE_VIDEO_BYTES + 1)
        .unwrap();
    let pin = videos::video_ref(&source.profile, "Big.mp4").unwrap();
    let mut hymn = song("Big Hymn", None, None);
    hymn.master = Some(Background::video(pin));
    let file = ScheduleFile {
        title: "Big".into(),
        items: vec![item(1, hymn)],
        scripture: Vec::new(),
    };
    let package = source.profile.join("big.selapackage");
    let summary = export(&source, &file, &package);
    assert_eq!(
        summary.videos_not_embedded,
        [("Big.mp4".to_owned(), VideoNotEmbedded::TooLarge)]
    );
    assert!(summary.videos_embedded.is_empty());
    assert!(
        summary.bytes < 1024 * 1024,
        "the video itself is not in the bundle"
    );
    // The pin is listed, so the receiver's preflight can ask for the file.
    let imported = import_schedule(&target.profile, &package, &no()).unwrap();
    assert_eq!(imported.videos_not_included, ["Big.mp4"]);
}

#[test]
fn a_damaged_video_entry_stores_nothing_and_leaves_no_temporary() {
    let source = machine(&["a"]);
    let target = machine(&["b"]);
    let (file, _, _) = video_service(&source);
    let package = source.profile.join("v.selapackage");
    export(&source, &file, &package);
    // Videos are stored, not deflated: flip one stored byte.
    let mut bytes = fs::read(&package).unwrap();
    let needle = clip(0x5a, 300_000);
    let at = bytes
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("the stored video bytes");
    bytes[at + 1000] ^= 0xFF;
    fs::write(&package, &bytes).unwrap();
    let error = import_schedule(&target.profile, &package, &no()).unwrap_err();
    assert!(matches!(error, Error::Damaged(_)), "{error:?}");
    let dir = videos::videos_dir(&target.profile);
    assert!(
        tree(&dir).is_empty(),
        "no half-stored video or temporary is left"
    );
}

#[test]
fn backups_carry_videos_and_restore_streams_them_back() {
    let source = machine(&["p"]);
    full_profile(&source);
    let bytes = clip(0x5a, 300_000);
    let pin = put_video(&source.profile, "Clip.mp4", &bytes);
    let backup = source.profile.parent().unwrap().join("b.selabackup");
    backup_profile(&source.profile, &backup, &no()).unwrap();
    let inspected = inspect(&backup).unwrap();
    assert!(
        inspected
            .files
            .iter()
            .any(|f| f.path == "Resources/Videos/Clip.mp4" && f.role == Role::Video)
    );
    assert_eq!(
        manifest_value(&inspected)["version"],
        serde_json::json!(2),
        "a backup with videos is version 2"
    );

    let target = machine(&["r"]);
    let destination = target.profile.join("restored");
    restore_profile(&backup, &destination, &no()).unwrap();
    assert_eq!(
        fs::read(destination.join("Resources/Videos/Clip.mp4")).unwrap(),
        bytes
    );
    assert!(videos::verify(&destination, &pin).is_ok());
}

#[test]
fn a_backup_skips_a_video_over_the_budget_and_keeps_going() {
    let source = machine(&["p"]);
    full_profile(&source);
    let dir = videos::videos_dir(&source.profile);
    fs::create_dir_all(&dir).unwrap();
    fs::File::create(dir.join("Huge.mp4"))
        .unwrap()
        .set_len(MAX_BUNDLE_VIDEO_BYTES + 1)
        .unwrap();
    put_video(&source.profile, "Small.mp4", &clip(3, 1000));
    let backup = source.profile.parent().unwrap().join("b.selabackup");
    let summary = backup_profile(&source.profile, &backup, &no()).unwrap();
    assert!(
        summary
            .skipped
            .contains(&("Resources/Videos/Huge.mp4".to_owned(), Skip::TooLarge))
    );
    let inspected = inspect(&backup).unwrap();
    assert!(
        inspected
            .files
            .iter()
            .any(|f| f.path == "Resources/Videos/Small.mp4")
    );
    assert!(!inspected.files.iter().any(|f| f.path.contains("Huge")));
    assert_eq!(
        manifest_value(&inspected)["version"],
        serde_json::json!(2),
        "Small.mp4 is inside, so the backup needs a reader that knows videos"
    );
}
