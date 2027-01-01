use super::*;
use crate::background::Background;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn song(title: &str) -> Song {
    Song {
        masters: Default::default(),
        title: title.into(),
        authors: "Original 作者".into(),
        copyright: "© test".into(),
        license: "test-only".into(),
        administrator: String::new(),
        song_number: String::new(),
        variants: vec![Variant {
            id: VariantId(Id([9; 16])),
            name: "Short".into(),
            occurrences: vec![Occurrence {
                id: OccurrenceId(Id([8; 16])),
                section: SectionId(Id([1; 16])),
            }],
        }],
        sections: vec![
            Section {
                elements: Default::default(),
                id: SectionId(Id([1; 16])),
                label: "Verse".into(),
                lyrics: "one\r\n\n二\n".into(),
                format: Default::default(),
                background: None,
            },
            Section {
                elements: Default::default(),
                id: SectionId(Id([2; 16])),
                label: String::new(),
                lyrics: String::new(),
                format: Default::default(),
                background: None,
            },
        ],
        master: None,
        looping: false,
    }
}

fn item(n: u8, title: &str) -> Item {
    Item {
        source: Version {
            id: Id([n; 16]),
            revision: i64::from(n),
        },
        song: song(title),
        arrangement: None,
        theme: None,
        remarks: None,
    }
}

fn file(items: Vec<Item>) -> ScheduleFile {
    ScheduleFile {
        title: "Sunday".into(),
        items,
        scripture: Vec::new(),
    }
}

fn value(file: &ScheduleFile) -> Value {
    serde_json::from_slice(&encode(file).unwrap()).unwrap()
}

#[test]
fn round_trips_order_titles_and_content() {
    let original = file(vec![item(3, "Zeta"), item(1, "Alpha"), item(3, "Zeta")]);
    let decoded = decode(&encode(&original).unwrap()).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn song_properties_round_trip_and_older_files_open_without_them() {
    let mut with = item(1, "Props");
    with.song.administrator = "Acme Music".into();
    with.song.song_number = "7654321".into();
    let original = file(vec![with, item(2, "Plain")]);
    let v = value(&original);
    assert_eq!(v["items"][0]["song"]["administrator"], "Acme Music");
    assert!(v["items"][1]["song"].get("administrator").is_none());
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);

    let mut old = value(&file(vec![item(2, "Plain")]));
    old["version"] = 2.into();
    let opened = decode(old.to_string().as_bytes()).unwrap();
    assert_eq!(opened.items[0].song.song_number, "");
    old["items"][0]["song"]["song_number"] = "12x".into();
    assert!(
        decode(old.to_string().as_bytes()).is_err(),
        "invalid number"
    );
}

#[test]
fn round_trips_empty_schedule() {
    let original = file(Vec::new());
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
}

#[test]
fn document_declares_format_and_version() {
    let v = value(&file(vec![item(1, "A")]));
    assert_eq!(v["format"], "sela-schedule");
    assert_eq!(v["version"], 4);
    assert_eq!(v["items"][0]["kind"], "song");
    assert_eq!(v["items"][0]["song"]["title"], "A");
}

#[test]
fn background_and_master_round_trip() {
    let mut s = song("Bg");
    let background = Background::color([10, 20, 30]);
    s.sections[0].background = Some(background.clone());
    s.master = Some(background);
    let original = file(vec![Item {
        source: Version {
            id: Id([4; 16]),
            revision: 2,
        },
        song: s,
        arrangement: None,
        theme: None,
        remarks: None,
    }]);
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
}

#[test]
fn elements_round_trip_as_version_11_and_only_they_raise_it() {
    let mut boxed = item(1, "Boxed");
    boxed.song.sections[0].elements = crate::element::tests::rich();
    let original = file(vec![boxed, item(2, "Plain")]);
    let mut v = value(&original);
    assert_eq!(v["version"], 11);
    assert!(
        v["items"][1]["song"]["sections"][0]
            .get("elements")
            .is_none()
    );
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    v["items"][0]["song"]["sections"][0]["elements"] = "0100".into();
    let damaged = decode(v.to_string().as_bytes());
    assert_eq!(damaged, Err(ReadError::Corrupt));
    // An older Sela says that the file is newer, not that it is damaged.
    let mut pictured = original;
    let elements = &mut pictured.items[1].song.sections[0].elements;
    elements
        .list
        .push(crate::element::tests::picture("Sun.png"));
    assert_eq!(value(&pictured)["version"], 12);
    assert_eq!(decode(&encode(&pictured).unwrap()).unwrap(), pictured);
    let elements = &mut pictured.items[1].song.sections[0].elements;
    elements.list = vec![crate::element::tests::film("Waves.mp4")];
    assert_eq!(value(&pictured)["version"], 12);
    assert_eq!(decode(&encode(&pictured).unwrap()).unwrap(), pictured);
}

#[test]
fn elements_of_themes_round_trip_as_version_13_and_only_they_raise_it() {
    use crate::{schedule::ItemTheme, theme::Theme};
    let mut theme = Theme::new("Church");
    theme.elements.list = vec![crate::element::tests::film("Waves.mp4")];
    let look = || Some(ItemTheme::new(theme.clone(), true));
    let mut themed = item(1, "Themed");
    themed.theme = look();
    let mut verses = scripture(0, "SYA", true);
    verses.theme = look();
    let mut read = file(Vec::new());
    read.scripture = vec![verses];
    // A slide that says something of its theme's.
    let mut bare = item(1, "Bare");
    bare.song.sections[0].elements.alone = true;
    for original in [file(vec![themed]), read, file(vec![bare])] {
        assert_eq!(value(&original)["version"], 13);
        assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    }
}

#[test]
fn kinds_of_slides_round_trip_as_version_14_and_only_they_raise_it() {
    use crate::element::{Elements, Role, SlideKind};
    let mut titled = item(1, "Titled");
    let mut elements = Elements::of_kind(SlideKind::Title);
    elements.holding_mut(Role::Title).unwrap().words = "Welcome".into();
    titled.song.sections[0].elements = elements;
    // It has no box that would tell.
    let mut blank = item(1, "Blank");
    blank.song.sections[0].elements = Elements::of_kind(SlideKind::Blank);
    for original in [file(vec![titled]), file(vec![blank])] {
        assert_eq!(value(&original)["version"], 14);
        assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    }
}

#[test]
fn masters_round_trip_as_version_15() {
    let mut original = item(1, "Notices");
    let [logo, sky] = ["Logo.png", "Sky.png"].map(crate::element::tests::picture);
    let masters =
        crate::element::tests::masters(logo.image().unwrap().clone(), sky.image().unwrap().clone());
    original.song.set_masters(masters);
    let original = file(vec![original]);
    assert_eq!(value(&original)["version"], 15);
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    let mut damaged = value(&original);
    damaged["items"][0]["song"]["masters"] = "01".into();
    assert!(decode(damaged.to_string().as_bytes()).is_err());
}

#[test]
fn masters_of_themes_round_trip_as_version_17_and_only_they_raise_it() {
    use crate::{element::SlideKind, look, schedule::ItemTheme, theme::tests};
    let church = tests::church();
    let look = || Some(ItemTheme::new(church.clone(), true));
    let mut themed = item(1, "Themed");
    themed.theme = look();
    let mut verses = scripture(0, "SYA", true);
    verses.theme = look();
    let mut read = file(Vec::new());
    read.scripture = vec![verses];
    // A presentation with one in it.
    let mut own = item(1, "Own");
    own.song = look::with_own_theme(&tests::slides_of(&[SlideKind::Title]), &church);
    for original in [file(vec![themed]), read, file(vec![own])] {
        assert_eq!(value(&original)["version"], 17);
        assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    }
}

#[test]
fn theme_snapshots_round_trip_and_older_files_open_without_them() {
    use crate::schedule::ItemTheme;
    use crate::theme::Theme;
    let themed = Theme {
        background: Some(Background::color([10, 20, 70])),
        ..Theme::new("Snapshot theme")
    };
    let mut explicit = item(1, "Explicit");
    explicit.theme = Some(ItemTheme::new(themed.clone(), true));
    let mut captured = item(2, "Captured");
    captured.theme = Some(ItemTheme::new(themed.clone(), false));
    let original = file(vec![explicit, captured, item(3, "None")]);
    let v = value(&original);
    assert_eq!(v["items"][0]["theme_explicit"], true);
    assert_eq!(v["items"][1]["theme_explicit"], false);
    assert!(v["items"][2].get("theme").is_none());
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);

    // A version 3 file never carries a theme; one written there is ignored.
    let mut old = v.clone();
    old["version"] = 3.into();
    let opened = decode(old.to_string().as_bytes()).unwrap();
    assert!(opened.items.iter().all(|i| i.theme.is_none()));

    // A damaged snapshot or flag is corrupt, never silently dropped.
    let mut bad = v.clone();
    bad["items"][0]["theme"] = "00ff".into();
    assert_eq!(decode(bad.to_string().as_bytes()), Err(ReadError::Corrupt));
    let mut flag = v;
    flag["items"][0]["theme_explicit"] = "yes".into();
    assert_eq!(decode(flag.to_string().as_bytes()), Err(ReadError::Corrupt));
}

#[test]
fn each_item_keeps_its_own_arrangement_and_version_1_still_opens() {
    let chosen = VariantId(Id([9; 16]));
    let mut copy = item(1, "Same");
    copy.arrangement = Some(chosen);
    let original = file(vec![item(1, "Same"), copy]);
    let written = value(&original);
    assert!(written["items"][0].get("arrangement").is_none());
    assert_eq!(written["items"][1]["arrangement"], id_hex(chosen.0));
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);

    let mut old = written.clone();
    old["version"] = 1.into();
    let opened = decode(old.to_string().as_bytes()).unwrap();
    assert_eq!(
        opened.items[1].arrangement, None,
        "v1 has no arrangement choice"
    );
    assert_eq!(opened.items[1].song, original.items[1].song);

    let mut stale = written;
    stale["items"][1]["arrangement"] = id_hex(Id([42; 16])).into();
    let opened = decode(stale.to_string().as_bytes()).unwrap();
    assert_eq!(
        opened.items[1].arrangement, None,
        "unknown variant is dropped"
    );
    stale["items"][1]["arrangement"] = 5.into();
    assert_eq!(
        decode(stale.to_string().as_bytes()),
        Err(ReadError::Corrupt)
    );
}

#[test]
fn extension_is_added_once() {
    let plain = with_extension(Path::new("C:/x/Sunday"));
    assert_eq!(plain, PathBuf::from("C:/x/Sunday.selaschedule"));
    assert_eq!(with_extension(&plain), plain);
    let upper = Path::new("C:/x/Sunday.SELASCHEDULE");
    assert_eq!(with_extension(upper), upper);
    assert_eq!(
        with_extension(Path::new("C:/x/Sunday.v2")),
        PathBuf::from("C:/x/Sunday.v2.selaschedule")
    );
}

fn scripture(position: usize, translation: &str, redistributable: bool) -> ScriptureItem {
    use crate::scripture::Book;
    let john = Book::from_number(43).unwrap();
    ScriptureItem {
        position,
        title: format!("John 3:16, 18 ({translation})"),
        snapshot: Snapshot {
            translation: translation.into(),
            name: "Synthetic “Bible”".into(),
            language: "id".into(),
            redistributable,
            verses: vec![
                (VerseId::new(john, 3, 16).unwrap(), "Pertama ünïcode".into()),
                (
                    VerseId::new(john, 3, 18).unwrap(),
                    "Third \"quoted\"".into(),
                ),
            ],
        },
        theme: None,
        remarks: None,
    }
}

#[test]
fn songs_only_schedules_stay_version_4_for_older_readers() {
    let v = value(&file(vec![item(1, "Alpha")]));
    assert_eq!(v["version"], 4);
}

#[test]
fn scripture_items_round_trip_in_place_as_version_5() {
    let mut original = file(vec![item(1, "Alpha"), item(2, "Beta")]);
    original.scripture = vec![scripture(0, "SYA", true), scripture(2, "USER", false)];
    let v = value(&original);
    assert_eq!(v["version"], 5);
    let kinds: Vec<&str> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["scripture", "song", "scripture", "song"]);
    assert_eq!(v["items"][0]["verses"][0][0], 43_003_016);
    assert_eq!(v["items"][2]["redistributable"], false);
    assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    // Only scripture is fine too.
    let mut only = file(Vec::new());
    only.scripture = vec![scripture(0, "SYA", true)];
    assert_eq!(decode(&encode(&only).unwrap()).unwrap(), only);
    // Looks of its slides, also of two that begin with one verse.
    let look = ItemTheme::new(Theme::new("All"), false);
    let verse = only.scripture[0].snapshot.verses[0].0;
    let look = look.with_verse((verse, 1), Theme::new("Second"));
    only.scripture[0].theme = Some(look.with_verse((verse, 0), Theme::new("First")));
    let mut dressed = value(&only);
    assert_eq!(dressed["version"], 10);
    assert_eq!(decode(&encode(&only).unwrap()).unwrap(), only);
    // Version 5 knew no look of verses: one written there is ignored.
    dressed["version"] = 5.into();
    let old = decode(&serde_json::to_vec(&dressed).unwrap()).unwrap();
    assert_eq!(old.scripture[0].theme, None);
}

#[test]
fn bad_scripture_items_are_refused_on_write_and_read() {
    let mut misplaced = file(vec![item(1, "Alpha")]);
    misplaced.scripture = vec![scripture(5, "SYA", true)];
    assert_eq!(encode(&misplaced), Err(WriteError::Invalid));
    let mut unordered = file(Vec::new());
    unordered.scripture = vec![scripture(1, "SYA", true), scripture(0, "SYA", true)];
    assert_eq!(encode(&unordered), Err(WriteError::Invalid));
    let mut empty = file(Vec::new());
    empty.scripture = vec![scripture(0, "SYA", true)];
    empty.scripture[0].snapshot.verses.clear();
    assert_eq!(encode(&empty), Err(WriteError::Invalid));

    let mut good = file(Vec::new());
    good.scripture = vec![scripture(0, "SYA", true)];
    let base = value(&good);
    let corrupt = |edit: &dyn Fn(&mut Value)| {
        let mut v = base.clone();
        edit(&mut v);
        decode(v.to_string().as_bytes())
    };
    assert_eq!(
        corrupt(&|v| v["items"][0]["verses"][0][0] = 99_001_001.into()),
        Err(ReadError::Corrupt),
        "a verse outside the canon"
    );
    assert_eq!(
        corrupt(&|v| v["items"][0]["verses"].as_array_mut().unwrap().reverse()),
        Err(ReadError::Corrupt),
        "verses out of order"
    );
    assert_eq!(
        corrupt(&|v| v["items"][0]["translation"] = "../x".into()),
        Err(ReadError::Corrupt)
    );
    assert_eq!(
        corrupt(&|v| v["items"][0]["verses"][0] = Value::from("x")),
        Err(ReadError::Corrupt)
    );
    // A version 3 or 4 file cannot carry scripture items.
    for version in [3, 4] {
        assert_eq!(
            corrupt(&|v| v["version"] = version.into()),
            Err(ReadError::Corrupt)
        );
    }
}

#[test]
fn video_backgrounds_round_trip_as_version_6_and_only_they_raise_it() {
    use crate::background::VideoRef;
    let video = Background::video(VideoRef {
        name: "Waves.mp4".into(),
        bytes: 123_456_789,
        fingerprint: [5; 32],
    });
    for place in ["master", "slide"] {
        let mut s = song("Motion");
        match place {
            "master" => s.master = Some(video.clone()),
            _ => s.sections[0].background = Some(video.clone()),
        }
        let original = file(vec![
            item(1, "Plain"),
            Item {
                source: Version {
                    id: Id([6; 16]),
                    revision: 1,
                },
                song: s,
                arrangement: None,
                theme: None,
                remarks: None,
            },
        ]);
        let v = value(&original);
        assert_eq!(v["version"], 6, "{place}");
        assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    }
    // A theme snapshot with a video background raises it too.
    let mut theme = crate::theme::Theme::new("Motion");
    let mut plain_video = item(2, "Whole");
    plain_video.song.master = Some(video.clone());
    theme.background = Some(video);
    let mut themed = file(vec![item(1, "Plain")]);
    themed.items[0].theme = Some(crate::schedule::ItemTheme::new(theme, true));
    assert_eq!(value(&themed)["version"], 6);
    assert_eq!(decode(&encode(&themed).unwrap()).unwrap(), themed);
    // A clip, on one of them, raises it once more.
    let part = themed.items[0].theme.as_mut().unwrap();
    if let Some(Background {
        fill: Fill::Video { clip, .. },
        ..
    }) = &mut part.theme.background
    {
        clip.start = 1_500;
    }
    themed.items.push(plain_video);
    assert_eq!(value(&themed)["version"], 7);
    assert_eq!(decode(&encode(&themed).unwrap()).unwrap(), themed);
    // Without video the older versions stay.
    assert_eq!(value(&file(vec![item(1, "Plain")]))["version"], 4);
}

#[test]
fn slides_that_go_on_and_loops_round_trip_as_version_8() {
    let timing = Some(crate::timing::Timing {
        advance: crate::timing::Advance::Automatic,
        delay: 1500,
        looped: false,
    });
    let mut looped = file(vec![item(1, "Loop")]);
    looped.items[0].song.looping = true;
    let mut timed = file(vec![item(1, "Timed")]);
    timed.items[0].song.sections[0].format.timing = timing;
    let mut themed = file(vec![item(1, "Themed")]);
    let mut theme = crate::theme::Theme::new("Slow");
    theme.format.timing = timing;
    themed.items[0].theme = Some(crate::schedule::ItemTheme::new(theme, true));
    for original in [looped, timed, themed] {
        assert_eq!(value(&original)["version"], 8);
        assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    }
}

#[test]
fn slides_that_loop_and_timed_masters_round_trip_as_version_16() {
    use crate::timing::{Advance, Timing};
    let mut looped = item(1, "Loop");
    looped.song.sections[0].format.timing = Timing::new(Advance::Click, 0, true);
    let mut timed = item(2, "Notices");
    let timing = Timing::new(Advance::Fixed, 5000, false);
    let masters = timed.song.masters().with_timing(None, timing);
    timed.song.set_masters(masters);
    for original in [file(vec![looped]), file(vec![timed])] {
        assert_eq!(value(&original)["version"], 16);
        assert_eq!(decode(&encode(&original).unwrap()).unwrap(), original);
    }
}

#[test]
fn newer_version_is_rejected_with_its_number() {
    let mut v = value(&file(Vec::new()));
    let newer = u64::from(VERSION) + 1;
    v["version"] = newer.into();
    assert_eq!(
        decode(v.to_string().as_bytes()),
        Err(ReadError::Newer(newer))
    );
    v["version"] = 0.into();
    assert_eq!(decode(v.to_string().as_bytes()), Err(ReadError::Corrupt));
}

#[test]
fn wrong_format_and_garbage_are_corrupt() {
    for bytes in [
        &b""[..],
        b"not json",
        b"[]",
        b"{}",
        b"{\"format\":\"other\",\"version\":1}",
        &[0xff, 0xfe, 0x00, 0x80],
    ] {
        assert_eq!(decode(bytes), Err(ReadError::Corrupt));
    }
}

#[test]
fn every_truncation_is_rejected() {
    let bytes = encode(&file(vec![item(1, "A"), item(2, "B")])).unwrap();
    for end in 0..bytes.len() - 1 {
        assert!(decode(&bytes[..end]).is_err(), "prefix of {end} bytes");
    }
}

#[test]
fn item_limit_title_limit_and_unknown_kind() {
    let mut many = value(&file(vec![item(1, "A")]));
    let one = many["items"][0].clone();
    many["items"] = Value::Array(vec![one.clone(); MAX_ITEMS + 1]);
    assert_eq!(
        decode(many.to_string().as_bytes()),
        Err(ReadError::TooManyItems)
    );
    many["items"] = Value::Array(vec![one.clone(); MAX_ITEMS]);
    assert_eq!(
        decode(many.to_string().as_bytes()).unwrap().items.len(),
        MAX_ITEMS
    );

    let mut long = value(&file(Vec::new()));
    long["title"] = "x".repeat(MAX_TITLE_BYTES + 1).into();
    assert_eq!(
        decode(long.to_string().as_bytes()),
        Err(ReadError::TitleTooLong)
    );
    long["title"] = "x".repeat(MAX_TITLE_BYTES).into();
    assert!(decode(long.to_string().as_bytes()).is_ok());

    let mut kind = value(&file(vec![item(1, "A")]));
    kind["items"][0]["kind"] = "video".into();
    assert_eq!(decode(kind.to_string().as_bytes()), Err(ReadError::Corrupt));
}

#[test]
fn encode_refuses_oversized_input() {
    let mut f = file(vec![item(1, "A")]);
    f.title = "x".repeat(MAX_TITLE_BYTES + 1);
    assert_eq!(encode(&f), Err(WriteError::Invalid));
    let f = file((0..=MAX_ITEMS).map(|_| item(1, "A")).collect());
    assert_eq!(encode(&f), Err(WriteError::Invalid));
}

#[test]
fn read_refuses_oversized_files_and_folders() {
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("big.selaschedule");
    let handle = fs::File::create(&big).unwrap();
    handle.set_len(MAX_FILE_BYTES as u64 + 1).unwrap();
    assert_eq!(read(&big), Err(ReadError::TooLarge));
    assert!(matches!(read(dir.path()), Err(ReadError::Unreadable(_))));
    assert_eq!(
        read(&dir.path().join("missing.selaschedule")),
        Err(ReadError::NotFound)
    );
}

#[test]
fn read_returns_what_write_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.selaschedule");
    let original = file(vec![item(1, "A")]);
    write_atomic(&path, &encode(&original).unwrap()).unwrap();
    assert_eq!(read(&path).unwrap(), original);
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(names.len(), 1, "no temporary file is left");
}

fn existing(dir: &Path) -> (PathBuf, Vec<u8>) {
    let path = dir.join("a.selaschedule");
    let before = encode(&file(vec![item(1, "Before")])).unwrap();
    fs::write(&path, &before).unwrap();
    (path, before)
}

fn only_target(dir: &Path) {
    assert_eq!(fs::read_dir(dir).unwrap().count(), 1, "temp file removed");
}

#[test]
fn partial_write_keeps_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let (path, before) = existing(dir.path());
    let after = encode(&file(vec![item(2, "After")])).unwrap();
    let result = write_atomic_with(
        &path,
        &after,
        |f, bytes| {
            f.write_all(&bytes[..bytes.len() / 2])?;
            Err(io::Error::other("disk full"))
        },
        |from, to| fs::rename(from, to),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    only_target(dir.path());
}

#[test]
fn failed_rename_keeps_previous_file() {
    let dir = tempfile::tempdir().unwrap();
    let (path, before) = existing(dir.path());
    let after = encode(&file(vec![item(2, "After")])).unwrap();
    let result = write_atomic_with(
        &path,
        &after,
        |f, bytes| f.write_all(bytes),
        |_, _| Err(io::Error::other("rename failed")),
    );
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    only_target(dir.path());
}

#[test]
fn read_only_target_is_refused_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let (path, before) = existing(dir.path());
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let after = encode(&file(vec![item(2, "After")])).unwrap();
    let result = write_atomic(&path, &after);
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&path, permissions).unwrap();
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(fs::read(&path).unwrap(), before);
    only_target(dir.path());
}

#[test]
fn missing_folder_fails_without_creating_anything() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("gone").join("a.selaschedule");
    assert!(write_atomic(&path, b"x").is_err());
    assert!(!path.exists());
}

fn wait(worker: &Worker) -> Reply {
    let start = Instant::now();
    loop {
        if let Some(reply) = worker.poll() {
            return reply;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no reply");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn worker_writes_and_reads_off_thread() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.selaschedule");
    let worker = Worker::start(default_writer()).unwrap();
    let original = file(vec![item(1, "A")]);
    assert!(worker.write(path.clone(), original.clone()));
    assert!(matches!(wait(&worker), Reply::Written(_, Ok(()))));
    assert!(worker.read(path));
    match wait(&worker) {
        Reply::Read(_, Ok(read)) => assert_eq!(read, original),
        other => panic!("{other:?}"),
    }
}

#[test]
fn worker_reports_write_failure() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("w.selaschedule");
    let writer: Writer = Arc::new(|_, _| Err(io::Error::other("injected")));
    let worker = Worker::start(writer).unwrap();
    assert!(worker.write(path.clone(), file(Vec::new())));
    assert!(matches!(
        wait(&worker),
        Reply::Written(_, Err(WriteError::Io(_)))
    ));
    assert!(!path.exists());
}

#[test]
fn submitting_returns_while_a_write_blocks() {
    let release = Arc::new(AtomicBool::new(false));
    let gate = Arc::clone(&release);
    let writer: Writer = Arc::new(move |_, _| {
        while !gate.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    });
    let worker = Worker::start(writer).unwrap();
    let start = Instant::now();
    assert!(worker.write(PathBuf::from("x"), file(Vec::new())));
    assert!(start.elapsed() < Duration::from_millis(250));
    assert!(worker.poll().is_none());
    release.store(true, Ordering::SeqCst);
    assert!(matches!(wait(&worker), Reply::Written(_, Ok(()))));
}

#[test]
fn full_queue_backpressures() {
    let release = Arc::new(AtomicBool::new(false));
    let gate = Arc::clone(&release);
    let writer: Writer = Arc::new(move |_, _| {
        while !gate.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    });
    let worker = Worker::start(writer).unwrap();
    let accepted = (0..16)
        .filter(|_| worker.write(PathBuf::from("x"), file(Vec::new())))
        .count();
    assert!(accepted <= QUEUE + 1);
    release.store(true, Ordering::SeqCst);
}

/// Version 9 is written only for a schedule that needs it, and what an older
/// file says about notes is ignored.
#[test]
fn titles_and_notes_round_trip_in_version_9_only() {
    let remarks = |title, note| crate::schedule::Remarks::new(title, note);
    let version = |bytes: &[u8]| {
        serde_json::from_slice::<Value>(bytes).unwrap()["version"]
            .as_u64()
            .unwrap()
    };
    let mut original = file(vec![item(1, "A"), item(2, "B")]);
    original.scripture = vec![scripture(1, "SYN", true)];
    assert_eq!(
        version(&encode(&original).unwrap()),
        u64::from(SCRIPTURE_VERSION)
    );
    original.items[1].remarks = remarks("Opening", "Band “only”");
    original.scripture[0].remarks = remarks("", "Read by Ana");
    let bytes = encode(&original).unwrap();
    assert_eq!(version(&bytes), u64::from(REMARKS_VERSION));
    assert_eq!(decode(&bytes).unwrap(), original);

    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    value["version"] = TIMING_VERSION.into();
    let older = decode(value.to_string().as_bytes()).unwrap();
    assert!(older.items.iter().all(|item| item.remarks.is_none()));
    value["version"] = REMARKS_VERSION.into();
    for damaged in [json!(7), json!("n".repeat(MAX_REMARK_BYTES + 1))] {
        value["items"][2]["note"] = damaged;
        assert_eq!(
            decode(value.to_string().as_bytes()),
            Err(ReadError::Corrupt)
        );
    }
}
