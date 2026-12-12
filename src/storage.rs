mod library;
mod session;
pub use library::{Collection, PAGE_SIZE};
pub use session::Startup;

use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use std::{error::Error, fs, path::PathBuf};

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
pub struct Preferences {
    pub language: Language,
    pub theme: Theme,
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ru,
    En,
}
#[derive(Clone, Copy, Serialize, serde::Deserialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
    Sand,
    Ocean,
}

pub struct Profile {
    pub root: PathBuf,
    db: Connection,
    _instance: Option<fs::File>,
}

const SCHEMA_VERSION: i32 = 3;

fn migrate(db: &mut Connection) -> Result<(), Box<dyn Error>> {
    // Take the write lock before reading the version so two starts cannot race.
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: i32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if !(0..=SCHEMA_VERSION).contains(&version) {
        return Err(format!(
            "Версия схемы профиля {version} не поддерживается (поддерживается {SCHEMA_VERSION})."
        )
        .into());
    }
    if version == 0 {
        tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS preferences
                    (id INTEGER PRIMARY KEY CHECK(id=1), language TEXT NOT NULL, theme TEXT NOT NULL);
                 INSERT INTO preferences (id, language, theme) VALUES (1,'ru','system')
                    ON CONFLICT(id) DO NOTHING;",
            )?;
    }
    if version < 2 {
        tx.execute_batch("CREATE TABLE visits (id INTEGER PRIMARY KEY, url TEXT NOT NULL, title TEXT NOT NULL, created INTEGER NOT NULL DEFAULT (unixepoch()));
            CREATE TABLE bookmarks (id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE, title TEXT NOT NULL, created INTEGER NOT NULL DEFAULT (unixepoch()));")?;
        tx.pragma_update(None, "user_version", 2)?;
    }
    if version < 3 {
        tx.execute_batch("CREATE TABLE startup (id INTEGER PRIMARY KEY CHECK(id=1), search TEXT NOT NULL, restore INTEGER NOT NULL, session TEXT);
            INSERT INTO startup VALUES (1,'DuckDuckGo',1,NULL);")?;
        tx.pragma_update(None, "user_version", 3)?;
    }
    tx.commit()?;
    Ok(())
}

impl Profile {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let root = std::env::current_exe()?
            .parent()
            .ok_or("Missing application directory")?
            .join("RuxData");
        fs::create_dir_all(&root)?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("instance.lock"))?;
        lock.try_lock()
            .map_err(|e| format!("Не удалось занять профиль Rux. Возможно, он уже открыт. {e}"))?;
        let db = Connection::open(root.join("settings.sqlite3"))?;
        let mut profile = Self::init(db, root)?;
        profile._instance = Some(lock);
        Ok(profile)
    }

    fn init(mut db: Connection, root: PathBuf) -> Result<Self, Box<dyn Error>> {
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        migrate(&mut db)?;
        Ok(Self {
            db,
            root,
            _instance: None,
        })
    }

    pub fn read(&self) -> rusqlite::Result<Preferences> {
        self.db.query_row(
            "SELECT language, theme FROM preferences WHERE id=1",
            [],
            |row| {
                let language: String = row.get(0)?;
                let theme: String = row.get(1)?;
                Ok(Preferences {
                    language: if language == "en" {
                        Language::En
                    } else {
                        Language::Ru
                    },
                    theme: match theme.as_str() {
                        "dark" => Theme::Dark,
                        "sand" => Theme::Sand,
                        "ocean" => Theme::Ocean,
                        "light" => Theme::Light,
                        _ => Theme::System,
                    },
                })
            },
        )
    }

    pub fn save(&self, prefs: Preferences) -> rusqlite::Result<()> {
        self.db.execute(
            "UPDATE preferences SET language=?1, theme=?2 WHERE id=1",
            params![
                match prefs.language {
                    Language::Ru => "ru",
                    Language::En => "en",
                },
                match prefs.theme {
                    Theme::Dark => "dark",
                    Theme::Sand => "sand",
                    Theme::Ocean => "ocean",
                    Theme::Light => "light",
                    Theme::System => "system",
                }
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn schema_version(db: &Connection) -> i32 {
        db.pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn legacy_preferences_survive_migration_and_reopen() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE preferences (id INTEGER PRIMARY KEY CHECK(id=1),
                 language TEXT NOT NULL, theme TEXT NOT NULL);
             INSERT INTO preferences VALUES (1,'en','dark');",
        )
        .unwrap();
        let profile = Profile::init(db, PathBuf::new()).unwrap();
        assert_eq!(schema_version(&profile.db), SCHEMA_VERSION);
        let reopened = Profile::init(profile.db, PathBuf::new()).unwrap();
        assert_eq!(
            reopened.read().unwrap(),
            Preferences {
                language: Language::En,
                theme: Theme::Dark
            }
        );
    }

    #[test]
    fn unsupported_schema_is_left_untouched() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "user_version", 99).unwrap();
        assert!(migrate(&mut db).unwrap_err().to_string().contains("99"));
        assert_eq!(schema_version(&db), 99);
        let tables: i64 = db
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type='table'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }

    #[test]
    fn invalid_legacy_schema_does_not_advance_version() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE preferences(id INTEGER PRIMARY KEY, language TEXT);
                          INSERT INTO preferences VALUES (1,'en');",
        )
        .unwrap();
        assert!(migrate(&mut db).is_err());
        assert_eq!(schema_version(&db), 0);
        let language: String = db
            .query_row("SELECT language FROM preferences WHERE id=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(language, "en");
    }
    #[test]
    fn palette_commands_round_trip_and_unknown_themes_fall_back() {
        let p = Profile::init(Connection::open_in_memory().unwrap(), PathBuf::new()).unwrap();
        for theme in [
            Theme::System,
            Theme::Light,
            Theme::Dark,
            Theme::Sand,
            Theme::Ocean,
        ] {
            p.save(Preferences {
                language: Language::En,
                theme,
            })
            .unwrap();
            assert_eq!(p.read().unwrap().theme, theme);
            let wire = serde_json::json!({"op":"setTheme","theme":theme});
            assert!(
                matches!(serde_json::from_value(wire), Ok(crate::events::Command::SetTheme{theme:value}) if value==theme)
            );
        }
        assert!(
            serde_json::from_str::<crate::events::Command>(
                r#"{"op":"setTheme","theme":"external"}"#
            )
            .is_err()
        );
        p.db.execute("UPDATE preferences SET theme='external'", [])
            .unwrap();
        assert_eq!(p.read().unwrap().theme, Theme::System);
    }

    #[test]
    fn preferences_round_trip() {
        let profile = Profile::init(Connection::open_in_memory().unwrap(), PathBuf::new()).unwrap();
        assert_eq!(schema_version(&profile.db), SCHEMA_VERSION);
        assert_eq!(
            profile.read().unwrap(),
            Preferences {
                language: Language::Ru,
                theme: Theme::System
            }
        );
        let prefs = Preferences {
            language: Language::En,
            theme: Theme::Dark,
        };
        profile.save(prefs).unwrap();
        assert_eq!(prefs, profile.read().unwrap());
    }
}
