use super::{Collection, Profile};
use rusqlite::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Widget {
    Quick,
    Session,
    Clock,
    Favorites,
    Recent,
    Note,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dashboard {
    widgets: Vec<Widget>,
    note: String,
    background: Option<String>,
}

impl Default for Dashboard {
    fn default() -> Self {
        Self {
            widgets: vec![Widget::Quick, Widget::Session],
            note: String::new(),
            background: None,
        }
    }
}
impl Dashboard {
    pub fn valid(&self) -> bool {
        self.widgets.len() <= 6
            && self
                .widgets
                .iter()
                .enumerate()
                .all(|(i, w)| !self.widgets[..i].contains(w))
            && self.note.chars().count() <= 4000
            && self.background.as_ref().is_none_or(|s| {
                s.len() == 7
                    && s.starts_with('#')
                    && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            })
    }
}
impl Profile {
    fn dashboard(&self) -> Result<Dashboard> {
        let config: Option<String> =
            self.db
                .query_row("SELECT dashboard FROM preferences WHERE id=1", [], |row| {
                    row.get(0)
                })?;
        Ok(config
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .filter(Dashboard::valid)
            .unwrap_or_default())
    }
    pub fn dashboard_view(&self, save: Option<Dashboard>) -> Result<serde_json::Value> {
        let config = match save {
            Some(data) if data.valid() => {
                self.db.execute(
                    "UPDATE preferences SET dashboard=?1 WHERE id=1",
                    [serde_json::json!(data).to_string()],
                )?;
                data
            }
            Some(_) => return Err(rusqlite::Error::InvalidQuery),
            None => self.dashboard()?,
        };
        let entries = |widget, collection| -> Result<Vec<super::library::Entry>> {
            if !config.widgets.contains(&widget) {
                return Ok(Vec::new());
            }
            let mut rows = self.list_entries(collection, 0, widget == Widget::Favorites)?;
            rows.truncate(5);
            Ok(rows)
        };
        Ok(serde_json::json!({"config":config,
            "favorites":entries(Widget::Favorites,Collection::Bookmarks)?,
            "recent":entries(Widget::Recent,Collection::History)?}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn widgets_round_trip_and_do_not_fetch_hidden_lists() {
        let p = Profile::init(
            rusqlite::Connection::open_in_memory().unwrap(),
            Default::default(),
        )
        .unwrap();
        p.record(Collection::History, "https://a.org/", "Page")
            .unwrap();
        assert_eq!(
            p.dashboard_view(None).unwrap()["recent"],
            serde_json::json!([])
        );
        let mut d = Dashboard {
            widgets: vec![Widget::Note, Widget::Recent],
            note: "Первая строка\nВторая".into(),
            background: Some("#123abc".into()),
        };
        assert_eq!(
            p.dashboard_view(Some(d.clone())).unwrap()["recent"][0]["title"],
            "Page"
        );
        let p = Profile::init(p.db, Default::default()).unwrap();
        assert_eq!(p.dashboard().unwrap(), d);
        d.widgets.push(Widget::Note);
        assert!(p.dashboard_view(Some(d.clone())).is_err());
        d.widgets.clear();
        d.background = Some("url(data:)".into());
        assert!(!d.valid());
        d.background = None;
        d.note = "x".repeat(4001);
        assert!(!d.valid());
        assert_eq!(p.dashboard().unwrap().widgets.len(), 2);
    }
}
