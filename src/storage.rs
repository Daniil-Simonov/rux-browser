use rusqlite::{Connection, params};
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
#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

pub struct Profile {
    pub root: PathBuf,
    db: Connection,
}

impl Profile {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let root = std::env::current_exe()?
            .parent()
            .ok_or("Missing application directory")?
            .join("RuxData");
        fs::create_dir_all(&root)?;
        let db = Connection::open(root.join("settings.sqlite3"))?;
        Self::init(db, root)
    }

    fn init(db: Connection, root: PathBuf) -> Result<Self, Box<dyn Error>> {
        db.busy_timeout(std::time::Duration::from_secs(3))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS preferences
          (id INTEGER PRIMARY KEY CHECK(id=1), language TEXT NOT NULL, theme TEXT NOT NULL);
          INSERT OR IGNORE INTO preferences VALUES (1,'ru','system');",
        )?;
        Ok(Self { db, root })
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
    #[test]
    fn preferences_round_trip() {
        let profile = Profile::init(Connection::open_in_memory().unwrap(), PathBuf::new()).unwrap();
        assert_eq!(profile.read().unwrap().language, Language::Ru);
        let prefs = Preferences {
            language: Language::En,
            theme: Theme::Dark,
        };
        profile.save(prefs).unwrap();
        assert_eq!(prefs, profile.read().unwrap());
    }
}
