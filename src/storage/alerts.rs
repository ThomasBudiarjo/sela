//! Alert templates (schema 11, M3-04) and their tokens (schema 12, M3-05) in
//! the library. Every write returns all of both, sorted by name.
use super::{collections::at, *};
use crate::{
    alerts::{
        Display,
        template::{Book, MAX_TEMPLATES, Style, Template, sort},
        token::{self, Kind, MAX_TOKENS, Token},
    },
    clocks::Format,
    format::Align,
    services::Part,
};

const ALIGNS: [Align; 3] = [Align::Left, Align::Center, Align::Right];

// `font` and `color` are NULL for the bundled family and the automatic color.
// `display` and `align` are places in `Display::ALL` and `ALIGNS`. `passes`
// NULL: until the alert is removed.
pub(super) const SCHEMA11: &str = "CREATE TABLE alert_templates(id BLOB PRIMARY KEY CHECK(length(id)=16), name TEXT NOT NULL CHECK(length(CAST(name AS BLOB))<=1024), text TEXT NOT NULL CHECK(length(CAST(text AS BLOB))<=1024), font TEXT CHECK(length(CAST(font AS BLOB))<=128), color BLOB CHECK(length(color)=3), bold INTEGER NOT NULL CHECK(bold IN (0,1)), italic INTEGER NOT NULL CHECK(italic IN (0,1)), underline INTEGER NOT NULL CHECK(underline IN (0,1)), shadow INTEGER NOT NULL CHECK(shadow IN (0,1)), outline INTEGER NOT NULL CHECK(outline IN (0,1)), display INTEGER NOT NULL, align INTEGER NOT NULL, passes INTEGER CHECK(passes BETWEEN 1 AND 9));
PRAGMA user_version=11;";

// `kind` follows EW's list of types: 0 text, 1 clock, 2 to 4 the start, the end
// and either of a service, 5 a time of day, 6 a period. `pattern` is a clock's,
// `seconds`, `format` (a place in `Format::ALL`) and `overrun` a countdown's.
pub(super) const SCHEMA12: &str = "CREATE TABLE alert_tokens(id BLOB PRIMARY KEY CHECK(length(id)=16), name TEXT NOT NULL CHECK(length(CAST(name AS BLOB))<=256), kind INTEGER NOT NULL, pattern TEXT CHECK(length(CAST(pattern AS BLOB))<=256), seconds INTEGER, format INTEGER, overrun INTEGER CHECK(overrun IN (0,1)));
ALTER TABLE alert_templates ADD COLUMN until BLOB REFERENCES alert_tokens(id) ON DELETE SET NULL;
PRAGMA user_version=12;";

impl Repository {
    pub fn alert_book(&self) -> Result<Book> {
        Ok(Book {
            templates: self.alert_templates()?,
            tokens: self.alert_tokens()?,
        })
    }

    fn alert_tokens(&self) -> Result<Vec<Token>> {
        let mut statement = self.db.prepare_cached(
            "SELECT id,name,kind,pattern,seconds,format,overrun FROM alert_tokens LIMIT ?",
        )?;
        let mut rows = statement.query([MAX_TOKENS as i64 + 1])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            let kind = match row.get(2)? {
                0 => Kind::Text,
                1 => Kind::Clock(row.get(3)?),
                kind @ 2..=4 => Kind::Service {
                    part: at(&Part::ALL, kind - 2)?,
                    format: at(&Format::ALL, row.get(5)?)?,
                    overrun: row.get(6)?,
                },
                kind @ (5 | 6) => {
                    let (seconds, overrun) = (row.get(4)?, row.get(6)?);
                    let format = at(&Format::ALL, row.get(5)?)?;
                    if kind == 5 {
                        Kind::Time {
                            second: seconds,
                            format,
                            overrun,
                        }
                    } else {
                        Kind::Period {
                            seconds,
                            format,
                            overrun,
                        }
                    }
                }
                _ => return Err(Error::Corrupt),
            };
            let token = Token {
                id: read_id(row.get(0)?)?,
                name: row.get(1)?,
                kind,
            };
            if !token.is_valid() {
                return Err(Error::Corrupt);
            }
            list.push(token);
        }
        if list.len() > MAX_TOKENS {
            return Err(Error::Corrupt);
        }
        token::sort(&mut list);
        Ok(list)
    }

    /// Adds a token, or replaces the one with its id. A new name also goes
    /// into the messages that mention the old one.
    pub fn save_alert_token(&mut self, token: &Token) -> Result<Book> {
        if !token.is_valid() {
            return Err(Error::Invalid);
        }
        let tokens = self.alert_tokens()?;
        let old = tokens.iter().find(|t| t.id == token.id);
        if token::find(&tokens, &token.name).is_some_and(|same| same.id != token.id) {
            return Err(Error::Conflict);
        }
        if old.is_none() && tokens.len() >= MAX_TOKENS {
            return Err(Error::Budget);
        }
        let templates = self.alert_templates()?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (kind, pattern, seconds, format, overrun) = match &token.kind {
            Kind::Text => (0, None, None, None, None),
            Kind::Clock(pattern) => (1, Some(pattern), None, None, None),
            Kind::Service {
                part,
                format,
                overrun,
            } => (
                2 + *part as i64,
                None,
                None,
                Some(*format as i64),
                Some(*overrun),
            ),
            Kind::Time {
                second,
                format,
                overrun,
            } => (5, None, Some(*second), Some(*format as i64), Some(*overrun)),
            Kind::Period {
                seconds,
                format,
                overrun,
            } => (
                6,
                None,
                Some(*seconds),
                Some(*format as i64),
                Some(*overrun),
            ),
        };
        // Not INSERT OR REPLACE: that deletes the row first, and templates
        // would lose the token they wait for.
        tx.execute(
            "INSERT INTO alert_tokens VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET name=?2,kind=?3,pattern=?4,seconds=?5,format=?6,overrun=?7",
            params![
                &token.id.0[..],
                token.name,
                kind,
                pattern,
                seconds,
                format,
                overrun
            ],
        )?;
        if let Some(old) = old.filter(|old| old.name != token.name) {
            for mut template in templates {
                let text = token::renamed(&template.text, old, &token.name);
                if text == template.text {
                    continue;
                }
                template.text = text;
                if !template.is_valid() {
                    return Err(Error::Invalid);
                }
                tx.execute(
                    "UPDATE alert_templates SET text=? WHERE id=?",
                    params![template.text, &template.id.0[..]],
                )?;
            }
        }
        tx.commit()?;
        self.alert_book()
    }

    /// Messages that mention it keep its name as text.
    pub fn delete_alert_token(&mut self, id: Id) -> Result<Book> {
        let gone = self
            .db
            .execute("DELETE FROM alert_tokens WHERE id=?", [&id.0[..]])?;
        if gone != 1 {
            return Err(Error::Missing);
        }
        self.alert_book()
    }

    fn alert_templates(&self) -> Result<Vec<Template>> {
        let mut statement = self.db.prepare_cached("SELECT id,name,text,font,color,bold,italic,underline,shadow,outline,display,align,passes,until FROM alert_templates LIMIT ?")?;
        let mut rows = statement.query([MAX_TEMPLATES as i64 + 1])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            let color: Option<Vec<u8>> = row.get(4)?;
            let template = Template {
                id: read_id(row.get(0)?)?,
                name: row.get(1)?,
                text: row.get(2)?,
                style: Style {
                    font: row.get(3)?,
                    color: color
                        .map(|c| <[u8; 3]>::try_from(c).map_err(|_| Error::Corrupt))
                        .transpose()?,
                    bold: row.get(5)?,
                    italic: row.get(6)?,
                    underline: row.get(7)?,
                    shadow: row.get(8)?,
                    outline: row.get(9)?,
                },
                display: at(&Display::ALL, row.get(10)?)?,
                align: at(&ALIGNS, row.get(11)?)?,
                passes: row.get(12)?,
                until: row.get::<_, Option<_>>(13)?.map(read_id).transpose()?,
            };
            if !template.is_valid() {
                return Err(Error::Corrupt);
            }
            list.push(template);
        }
        if list.len() > MAX_TEMPLATES {
            return Err(Error::Corrupt);
        }
        sort(&mut list);
        Ok(list)
    }

    /// Adds a template, or replaces the one with its id.
    pub fn save_alert_template(&mut self, template: &Template) -> Result<Book> {
        if !template.is_valid() {
            return Err(Error::Invalid);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let others: i64 = tx.query_row(
            "SELECT count(*) FROM alert_templates WHERE id<>?",
            [&template.id.0[..]],
            |r| r.get(0),
        )?;
        if others >= MAX_TEMPLATES as i64 {
            return Err(Error::Budget);
        }
        let style = &template.style;
        let align = ALIGNS.iter().position(|a| *a == template.align);
        tx.execute(
            "INSERT OR REPLACE INTO alert_templates VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                &template.id.0[..],
                template.name,
                template.text,
                style.font,
                style.color.map(|c| c.to_vec()),
                style.bold,
                style.italic,
                style.underline,
                style.shadow,
                style.outline,
                template.display as i64,
                align.map(|at| at as i64),
                template.passes,
                template.until.map(|id| id.0.to_vec()),
            ],
        )?;
        tx.commit()?;
        self.alert_book()
    }

    pub fn delete_alert_template(&mut self, id: Id) -> Result<Book> {
        let gone = self
            .db
            .execute("DELETE FROM alert_templates WHERE id=?", [&id.0[..]])?;
        if gone != 1 {
            return Err(Error::Missing);
        }
        self.alert_book()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn template(id: u8, name: &str) -> Template {
        Template {
            name: name.into(),
            text: format!("Text of {name}"),
            ..Template::new(Id([id; 16]))
        }
    }

    #[test]
    fn templates_keep_every_field_over_a_restart_and_sort_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let mut repo = Repository::open(&path).unwrap();
        let full = Template {
            style: Style {
                font: Some("Bauhaus 93".into()),
                color: Some([1, 2, 3]),
                bold: false,
                italic: true,
                underline: false,
                shadow: true,
                outline: false,
            },
            display: Display::WhenNeeded,
            align: Align::Right,
            passes: None,
            ..template(1, "women")
        };
        repo.save_alert_template(&full).unwrap();
        repo.save_alert_template(&template(2, "Men")).unwrap();
        let mut men = template(2, "Men");
        men.display = Display::Static;
        men.align = Align::Left;
        men.passes = Some(9);
        men.style.underline = true;
        men.style.outline = true;
        repo.save_alert_template(&men).unwrap();
        drop(repo);
        let mut repo = Repository::open(&path).unwrap();
        assert_eq!(repo.alert_templates().unwrap(), [men, full.clone()]);
        let left = repo.delete_alert_template(Id([2; 16])).unwrap();
        assert_eq!(left.templates, [full]);
        assert_eq!(repo.delete_alert_template(Id([2; 16])), Err(Error::Missing));
    }

    #[test]
    fn templates_outside_the_bounds_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mut repo = Repository::open(&dir.path().join("library")).unwrap();
        let bad = |edit: fn(&mut Template)| {
            let mut template = template(1, "Name");
            edit(&mut template);
            template
        };
        for template in [
            bad(|t| t.name.clear()),
            bad(|t| t.text.clear()),
            bad(|t| t.text = "two\nlines".into()),
            bad(|t| t.text = "é".repeat(201)),
            bad(|t| t.passes = Some(0)),
            bad(|t| t.passes = Some(10)),
            bad(|t| t.style.font = Some(String::new())),
        ] {
            assert_eq!(
                repo.save_alert_template(&template),
                Err(Error::Invalid),
                "{template:?}"
            );
        }
        // 200 characters of four bytes fit the column.
        repo.save_alert_template(&bad(|t| t.text = "\u{1F697}".repeat(200)))
            .unwrap();
        for id in 2..=MAX_TEMPLATES as u8 {
            repo.save_alert_template(&template(id, "More")).unwrap();
        }
        assert_eq!(
            repo.save_alert_template(&template(255, "One too many")),
            Err(Error::Budget)
        );
        assert!(repo.save_alert_template(&template(1, "Changed")).is_ok());
    }

    /// A schema 10 library: a current one without the templates table.
    fn schema10(path: &std::path::Path) -> Version {
        let mut repo = Repository::open(path).unwrap();
        let song = Song {
            masters: Default::default(),
            title: "Ten".into(),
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
                lyrics: "x".into(),
                format: SlideFormat::default(),
                background: None,
            }],
            master: None,
            looping: false,
        };
        let v = repo.save_song(None, song).unwrap();
        drop(repo);
        Connection::open(path)
            .unwrap()
            .execute_batch(
                "DROP TABLE song_masters; DROP TABLE section_elements; DROP TABLE song_loops; DROP TABLE media_files; DROP TABLE collection_media; ALTER TABLE collections DROP COLUMN shelf; ALTER TABLE collections DROP COLUMN types; DROP TABLE alert_templates; DROP TABLE alert_tokens; PRAGMA user_version=10;",
            )
            .unwrap();
        v
    }

    fn token(id: u8, name: &str, kind: Kind) -> Token {
        let id = Id([id; 16]);
        let name = name.into();
        Token { id, name, kind }
    }

    #[test]
    fn tokens_keep_every_field_and_follow_their_messages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let mut repo = Repository::open(&path).unwrap();
        let mut start = token(
            3,
            "start",
            Kind::Time {
                second: 36_000,
                format: Format::HoursMinutesLastSeconds,
                overrun: false,
            },
        );
        let all = [
            token(1, "Clock", Kind::Clock("hh:nn am/pm".into())),
            token(
                2,
                "Five",
                Kind::Period {
                    seconds: 300,
                    format: Format::HoursMinutes,
                    overrun: true,
                },
            ),
            token(4, "Plate", Kind::Text),
            start.clone(),
        ];
        for token in all.iter().rev() {
            repo.save_alert_token(token).unwrap();
        }
        let waiting = Template {
            text: "In {START} or {Five}".into(),
            passes: None,
            until: Some(start.id),
            ..template(1, "Waiting")
        };
        repo.save_alert_template(&waiting).unwrap();
        drop(repo);
        let mut repo = Repository::open(&path).unwrap();
        let book = repo.alert_book().unwrap();
        assert_eq!(book.tokens, all);
        assert_eq!(book.templates, [waiting]);

        // A new name reaches the text, and the message still waits for it.
        start.name = "Begin".into();
        let book = repo.save_alert_token(&start).unwrap();
        assert_eq!(book.templates[0].text, "In {Begin} or {Five}");
        assert_eq!(book.templates[0].until, Some(start.id));
        let taken = token(9, "BEGIN", Kind::Text);
        assert_eq!(repo.save_alert_token(&taken), Err(Error::Conflict));
        // Without it the message stays until it is removed.
        let book = repo.delete_alert_token(start.id).unwrap();
        assert_eq!(book.tokens.len(), 3);
        assert_eq!(book.templates[0].text, "In {Begin} or {Five}");
        assert_eq!(
            (book.templates[0].until, book.templates[0].passes),
            (None, None)
        );
        assert_eq!(repo.delete_alert_token(start.id), Err(Error::Missing));
    }

    #[test]
    fn a_token_name_that_makes_a_message_too_long_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut repo = Repository::open(&dir.path().join("library")).unwrap();
        let mut long = token(1, "T", Kind::Text);
        repo.save_alert_token(&long).unwrap();
        let full = Template {
            text: format!("{{T}}{}", "x".repeat(197)),
            ..template(1, "Full")
        };
        repo.save_alert_template(&full).unwrap();
        long.name = "Two".into();
        assert_eq!(repo.save_alert_token(&long), Err(Error::Invalid));
        let book = repo.alert_book().unwrap();
        assert_eq!((&*book.tokens[0].name, &book.templates[0]), ("T", &full));
    }

    /// A schema 11 library with one template: a current one without tokens.
    fn schema11(path: &std::path::Path) {
        let mut repo = Repository::open(path).unwrap();
        repo.save_alert_template(&template(1, "Kept")).unwrap();
        drop(repo);
        Connection::open(path)
            .unwrap()
            .execute_batch(
                "DROP TABLE song_masters; DROP TABLE section_elements; DROP TABLE song_loops; DROP TABLE media_files; DROP TABLE collection_media; ALTER TABLE collections DROP COLUMN shelf; ALTER TABLE collections DROP COLUMN types; ALTER TABLE alert_templates DROP COLUMN until; DROP TABLE alert_tokens; PRAGMA user_version=11;",
            )
            .unwrap();
    }

    #[test]
    fn schema11_migration_keeps_the_templates_behind_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema11(&path);
        let mut repo = Repository::open(&path).unwrap();
        assert_eq!(library_schema(&path), Ok(newest_schema()));
        let book = repo.alert_book().unwrap();
        assert_eq!(book.templates, [template(1, "Kept")]);
        assert!(book.tokens.is_empty());
        repo.save_alert_token(&token(1, "New", Kind::Text)).unwrap();
        let backup = dir.path().join("library.schema11-backup");
        assert_eq!(library_schema(&backup), Ok(11));
    }

    #[test]
    fn schema11_migration_abort_keeps_schema11_and_the_verified_backup() {
        const CHILD: &str = "SELA_ABORT_MIGRATION_SCHEMA12";
        if let Some(path) = std::env::var_os(CHILD) {
            let _ = Repository::open(std::path::Path::new(&path));
            panic!("schema 12 abort hook did not run");
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema11(&path);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::alerts::tests::schema11_migration_abort_keeps_schema11_and_the_verified_backup",
            ])
            .env(CHILD, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(library_schema(&path), Ok(11));
        assert_eq!(
            library_schema(&dir.path().join("library.schema11-backup")),
            Ok(11)
        );
    }

    #[test]
    fn schema10_migration_adds_no_templates_behind_a_verified_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        let v = schema10(&path);
        let mut repo = Repository::open(&path).unwrap();
        assert_eq!(library_schema(&path), Ok(newest_schema()));
        assert!(repo.alert_templates().unwrap().is_empty());
        repo.save_alert_template(&template(1, "After")).unwrap();
        assert_eq!(repo.song(v).unwrap().title, "Ten");
        let backup = dir.path().join("library.schema10-backup");
        assert_eq!(library_schema(&backup), Ok(10));
        let old = Repository::open_internal(&backup, false).unwrap();
        assert_eq!(old.song(v).unwrap().title, "Ten");
    }

    #[test]
    fn schema10_migration_abort_keeps_schema10_and_the_verified_backup() {
        const CHILD: &str = "SELA_ABORT_MIGRATION_SCHEMA11";
        if let Some(path) = std::env::var_os(CHILD) {
            let _ = Repository::open(std::path::Path::new(&path));
            panic!("schema 11 abort hook did not run");
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("library");
        schema10(&path);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::alerts::tests::schema10_migration_abort_keeps_schema10_and_the_verified_backup",
            ])
            .env(CHILD, &path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(!status.success());
        assert_eq!(library_schema(&path), Ok(10));
        assert_eq!(
            library_schema(&dir.path().join("library.schema10-backup")),
            Ok(10)
        );
    }
}
