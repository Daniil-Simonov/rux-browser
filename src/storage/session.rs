use super::Profile;
use crate::{navigation::Search, tabs::spaces::Snapshot};
use rusqlite::{Result, params};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub struct Startup {
    pub search: Search,
    pub restore: bool,
}

impl Profile {
    pub fn startup(&self) -> Result<(Startup, Snapshot)> {
        self.db.query_row(
            "SELECT search,restore,session FROM startup WHERE id=1",
            [],
            |row| {
                let name: String = row.get(0)?;
                let restore = row.get(1)?;
                let raw: Option<String> = row.get(2)?;
                let search = match name.as_str() {
                    "Google" => Search::Google,
                    "Bing" => Search::Bing,
                    _ => Search::DuckDuckGo,
                };
                let session = if restore {
                    raw.as_deref()
                        .and_then(|s| serde_json::from_str(s).ok())
                        .unwrap_or_default()
                } else {
                    Snapshot::default()
                };
                Ok((Startup { search, restore }, session))
            },
        )
    }

    pub fn save_startup(
        &self,
        settings: Startup,
        session: &Snapshot,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let json = if settings.restore {
            Some(serde_json::to_string(session)?)
        } else {
            None
        };
        self.db.execute(
            "UPDATE startup SET search=?1,restore=?2,session=?3 WHERE id=1",
            params![settings.search.name(), settings.restore, json],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tabs::Tabs;
    #[test]
    fn snapshot_survives_abrupt_exit() {
        let mut tabs = Tabs::default();
        for path in ["one", "two", "three"] {
            let id = tabs.add();
            tabs.get_mut(id).unwrap().url = format!("https://example.org/{path}");
        }
        tabs.select(2);
        let action =
            serde_json::from_str(r#"{"kind":"create","name":"Работа","color":"blue"}"#).unwrap();
        tabs.apply_group(action);
        tabs.apply_group(crate::tabs::GroupAction::Toggle { id: 1 });
        let parent = std::env::var("RUX_TEST_PARENT_PID")
            .ok()
            .and_then(|s| s.parse::<u32>().ok());
        let pid = parent.unwrap_or_else(std::process::id);
        let nonce = std::env::var("RUX_TEST_NONCE")
            .ok()
            .and_then(|s| s.parse::<u128>().ok())
            .unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            });
        let path = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("session-{pid}-{nonce}.sqlite3"));
        if parent.is_some() {
            std::fs::File::create_new(&path).unwrap();
            let profile = Profile::init(
                rusqlite::Connection::open(&path).unwrap(),
                Default::default(),
            )
            .unwrap();
            profile
                .save_startup(
                    Startup {
                        search: Search::Google,
                        restore: true,
                    },
                    &Snapshot::Legacy(tabs.session()),
                )
                .unwrap();
            // Simulate process loss during the next, uncommitted write.
            profile
                .db
                .execute_batch("BEGIN IMMEDIATE; UPDATE startup SET session=NULL;")
                .unwrap();
            std::process::exit(19);
        }
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::session::tests::snapshot_survives_abrupt_exit",
            ])
            .env("RUX_TEST_PARENT_PID", pid.to_string())
            .env("RUX_TEST_NONCE", nonce.to_string())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(19));
        let profile = Profile::init(
            rusqlite::Connection::open(&path).unwrap(),
            Default::default(),
        )
        .unwrap();
        let (settings, saved) = profile.startup().unwrap();
        assert_eq!(settings.search, Search::Google);
        assert_eq!(
            crate::tabs::spaces::Workspaces::restore(saved)
                .tabs()
                .session(),
            tabs.session()
        );
        drop(profile);
        let journal = path.with_extension("sqlite3-journal");
        std::fs::remove_file(path).unwrap();
        if journal.exists() {
            std::fs::remove_file(journal).unwrap();
        }
    }

    #[test]
    fn session_restores_order_and_selection_and_can_be_disabled() {
        let p = Profile::init(
            rusqlite::Connection::open_in_memory().unwrap(),
            Default::default(),
        )
        .unwrap();
        let mut tabs = Tabs::default();
        let first = tabs.add();
        tabs.add();
        tabs.select(first);
        tabs.get_mut(first).unwrap().url = "https://example.org/".into();
        let mut settings = Startup {
            search: Search::Bing,
            restore: true,
        };
        p.save_startup(settings, &Snapshot::Legacy(tabs.session()))
            .unwrap();
        let (stored, saved) = p.startup().unwrap();
        assert_eq!(stored.search, Search::Bing);
        assert_eq!(
            crate::tabs::spaces::Workspaces::restore(saved)
                .tabs()
                .session(),
            tabs.session()
        );
        settings.restore = false;
        p.save_startup(settings, &Snapshot::Legacy(tabs.session()))
            .unwrap();
        assert_eq!(p.startup().unwrap().1, Snapshot::default());
        let present: bool =
            p.db.query_row("SELECT session IS NOT NULL FROM startup", [], |r| r.get(0))
                .unwrap();
        assert!(!present);
    }
}
