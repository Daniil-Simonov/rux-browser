use super::Profile;
use crate::{navigation::Search, tabs::Session};
use rusqlite::{Result, params};
use serde::Serialize;

#[derive(Clone, Copy, Serialize)]
pub struct Startup {
    pub search: Search,
    pub restore: bool,
}

impl Profile {
    pub fn startup(&self) -> Result<(Startup, Session)> {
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
                    Session::default()
                };
                Ok((Startup { search, restore }, session))
            },
        )
    }

    pub fn save_startup(
        &self,
        settings: Startup,
        session: &Session,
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
        p.save_startup(settings, &tabs.session()).unwrap();
        let (stored, saved) = p.startup().unwrap();
        assert_eq!(stored.search, Search::Bing);
        assert_eq!(Tabs::restore(saved).session(), tabs.session());
        settings.restore = false;
        p.save_startup(settings, &tabs.session()).unwrap();
        assert_eq!(p.startup().unwrap().1, Session::default());
        let present: bool =
            p.db.query_row("SELECT session IS NOT NULL FROM startup", [], |r| r.get(0))
                .unwrap();
        assert!(!present);
    }
}
