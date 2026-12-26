use super::Profile;
use crate::navigation;
use rusqlite::{OptionalExtension, Result, params};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Collection {
    History,
    Bookmarks,
}

#[derive(Serialize)]
pub struct Entry {
    id: i64,
    url: String,
    title: String,
    created: Option<i64>,
    favorite: bool,
}

pub const PAGE_SIZE: usize = 50;

#[derive(Serialize)]
pub struct Match {
    list: Collection,
    title: String,
    url: String,
}

fn contains_terms(text: &str, terms: &[String]) -> bool {
    let haystack = text.to_lowercase();
    terms.iter().all(|term| {
        let mut chars = haystack.chars();
        term.chars().all(|c| chars.any(|x| x == c))
    })
}

fn find(db: &rusqlite::Connection, query: &str) -> Result<Vec<Match>> {
    let terms: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut found = Vec::new();
    if terms.is_empty() {
        return Ok(found);
    }
    for (list, sql) in [
        (
            Collection::Bookmarks,
            "SELECT title,url FROM bookmarks ORDER BY id DESC",
        ),
        (
            Collection::History,
            "SELECT title,url FROM visits ORDER BY id DESC",
        ),
    ] {
        let mut statement = db.prepare(sql)?;
        let mut rows = statement.query([])?;
        let mut seen = std::collections::HashSet::new();
        while let Some(row) = rows.next()? {
            let url: &str = row.get_ref(1)?.as_str().unwrap_or_default();
            let title: &str = row.get_ref(0)?.as_str().unwrap_or_default();
            if !seen.contains(url)
                && url.len() <= 8192
                && contains_terms(&format!("{title} {url}"), &terms)
                && navigation::allowed(url)
            {
                seen.insert(url.to_owned());
                found.push(Match {
                    list,
                    title: title.chars().take(256).collect(),
                    url: url.into(),
                });
                if seen.len() >= 12 {
                    break;
                }
            }
        }
    }
    Ok(found)
}
impl Profile {
    pub fn search_worker(
        &self,
        proxy: crate::events::Proxy,
    ) -> std::io::Result<std::sync::mpsc::Sender<String>> {
        let path = self.root.join("settings.sqlite3");
        let (sender, receiver) = std::sync::mpsc::channel::<String>();
        std::thread::Builder::new()
            .name("library-search".into())
            .spawn(move || {
                while let Ok(mut query) = receiver.recv() {
                    for latest in receiver.try_iter() {
                        query = latest;
                    }
                    let results = rusqlite::Connection::open_with_flags(
                        &path,
                        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                    )
                    .and_then(|db| find(&db, &query));
                    let payload = serde_json::json!({"query":query,"rows":results.ok()});
                    crate::events::post(&proxy, crate::events::Event::Matches(payload));
                }
            })?;
        Ok(sender)
    }

    pub fn remove_bookmark(&self, url: &str) -> Result<bool> {
        Ok(self
            .db
            .execute("DELETE FROM bookmarks WHERE url=?1", [url])?
            > 0)
    }

    pub fn bookmarked(&self, url: &str) -> Result<bool> {
        self.db
            .prepare_cached("SELECT 1 FROM bookmarks WHERE url=?1")?
            .exists([url])
    }

    pub fn record(&self, list: Collection, url: &str, title: &str) -> Result<()> {
        if !navigation::allowed(url) {
            return Ok(());
        }
        // Reloading or restoring the last page continues the same visit.
        if list == Collection::History
            && self.db.execute(
                "UPDATE visits SET title=?2,created=unixepoch()
                WHERE id=(SELECT max(id) FROM visits) AND url=?1",
                params![url, title],
            )? > 0
        {
            return Ok(());
        }
        let sql = match list {
            Collection::History => {
                "INSERT INTO visits(url,title,created) VALUES (?1,?2,unixepoch())"
            }
            Collection::Bookmarks => {
                "INSERT INTO bookmarks(url,title,created) VALUES (?1,?2,unixepoch())
                ON CONFLICT(url) DO UPDATE SET title=excluded.title"
            }
        };
        self.db.execute(sql, params![url, title])?;
        Ok(())
    }

    /// Moves the latest visit to a new address. False when it is a different page by now.
    pub fn move_latest(&self, from: &str, to: &str, title: &str) -> Result<bool> {
        Ok(navigation::allowed(to)
            && self.db.execute(
                "UPDATE visits SET url=?2,title=?3,created=unixepoch()
                WHERE id=(SELECT max(id) FROM visits) AND url=?1",
                params![from, to, title],
            )? > 0)
    }

    /// The last known title of an address, for tabs that are not loaded yet.
    pub fn title(&self, url: &str) -> Result<Option<String>> {
        self.db
            .query_row(
                "SELECT title FROM visits WHERE url=?1 AND title<>'' ORDER BY id DESC LIMIT 1",
                [url],
                |row| row.get(0),
            )
            .optional()
    }

    /// Corrects the title of the latest visit if it is still the same page.
    pub fn retitle(&self, url: &str, title: &str) -> Result<()> {
        self.db.execute(
            "UPDATE visits SET title=?2 WHERE id=(SELECT max(id) FROM visits) AND url=?1",
            params![url, title],
        )?;
        Ok(())
    }

    pub fn entries(&self, list: Collection, page: u32) -> Result<Vec<Entry>> {
        self.list_entries(list, page, false)
    }
    pub(super) fn list_entries(
        &self,
        list: Collection,
        page: u32,
        favorites: bool,
    ) -> Result<Vec<Entry>> {
        let sql = match list {
            Collection::History => {
                "SELECT id,url,title,created,0 FROM visits ORDER BY id DESC LIMIT ?1 OFFSET ?2"
            }
            Collection::Bookmarks if favorites => {
                "SELECT id,url,title,created,favorite FROM bookmarks WHERE favorite=1 ORDER BY id DESC LIMIT ?1 OFFSET ?2"
            }
            Collection::Bookmarks => {
                "SELECT id,url,title,created,favorite FROM bookmarks ORDER BY id DESC LIMIT ?1 OFFSET ?2"
            }
        };
        self.db
            .prepare(sql)?
            .query_map(
                params![PAGE_SIZE as i64 + 1, i64::from(page) * PAGE_SIZE as i64],
                |r| {
                    Ok(Entry {
                        id: r.get(0)?,
                        url: r.get(1)?,
                        title: r.get(2)?,
                        created: r.get(3)?,
                        favorite: r.get(4)?,
                    })
                },
            )?
            .collect()
    }

    pub fn favorite(&self, id: i64, enabled: bool) -> Result<()> {
        self.db.execute(
            "UPDATE bookmarks SET favorite=?1 WHERE id=?2",
            params![enabled, id],
        )?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<()> {
        self.db.execute("DELETE FROM visits", [])?;
        Ok(())
    }

    pub fn remove(&self, list: Collection, id: i64) -> Result<()> {
        let sql = match list {
            Collection::History => "DELETE FROM visits WHERE id=?1",
            Collection::Bookmarks => "DELETE FROM bookmarks WHERE id=?1",
        };
        self.db.execute(sql, [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    #[test]
    fn command_search_finds_older_entries_and_deduplicates_history() {
        let p = Profile::init(Connection::open_in_memory().unwrap(), Default::default()).unwrap();
        for list in [
            Collection::Bookmarks,
            Collection::History,
            Collection::History,
        ] {
            p.record(list, "https://a.org/", "Азбука").unwrap();
        }
        for i in 0..70 {
            p.record(
                Collection::History,
                &format!("https://example.org/{i}"),
                "other",
            )
            .unwrap();
        }
        let rows = find(&p.db, "АЗК").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].list, Collection::Bookmarks);
        assert_eq!(find(&p.db, "example").unwrap().len(), 12);
        assert!(find(&p.db, "  ").unwrap().is_empty());
    }

    #[test]
    fn history_joins_reloads_but_keeps_returns() {
        let p = Profile::init(Connection::open_in_memory().unwrap(), Default::default()).unwrap();
        for (url, title) in [("a", ""), ("a", "A"), ("b", "B"), ("a", "A")] {
            p.record(Collection::History, &format!("https://{url}.org/"), title)
                .unwrap();
        }
        p.retitle("https://b.org/", "wrong").unwrap();
        p.retitle("https://a.org/", "late").unwrap();
        let titles: Vec<_> = p
            .entries(Collection::History, 0)
            .unwrap()
            .into_iter()
            .map(|e| e.title)
            .collect();
        assert_eq!(titles, ["late", "B", "A"]);
        let moved = |from, to| p.move_latest(from, to, "late").unwrap();
        assert!(!moved("https://b.org/", "https://c.org/"));
        assert!(!moved("https://a.org/", "file:///C:/test"));
        assert!(moved("https://a.org/", "https://c.org/"));
        assert!(moved("https://c.org/", "https://a.org/"));
        assert_eq!(p.entries(Collection::History, 0).unwrap().len(), 3);
        let title = |url| p.title(url).unwrap();
        assert_eq!(title("https://a.org/").as_deref(), Some("late"));
        assert_eq!(title("https://unknown.org/"), None);
    }

    #[test]
    fn missing_timestamp_keeps_the_rest_of_history_readable() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE preferences(id INTEGER PRIMARY KEY);
            CREATE TABLE visits(id INTEGER PRIMARY KEY,url TEXT,title TEXT,created INTEGER);
            INSERT INTO visits VALUES(1,'https://a.org/','Older',NULL); PRAGMA user_version=5;",
        )
        .unwrap();
        let p = Profile::init(db, Default::default()).unwrap();
        p.record(Collection::History, "https://b.org/", "Later")
            .unwrap();
        let rows = p.entries(Collection::History, 0).unwrap();
        assert!(rows[0].created.is_some());
        assert_eq!(rows[1].created, None);
    }
    #[test]
    fn migrate_v4_favorites_are_opt_in_and_survive_updates() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE preferences(id INTEGER PRIMARY KEY);
          CREATE TABLE bookmarks(id INTEGER PRIMARY KEY,url TEXT UNIQUE,title TEXT, created INTEGER);
          INSERT INTO bookmarks VALUES(1,'https://a.org/','a',1); PRAGMA user_version=4;").unwrap();
        let p = Profile::init(db, Default::default()).unwrap();
        let favorites = || p.list_entries(Collection::Bookmarks, 0, true).unwrap();
        assert!(favorites().is_empty());
        p.favorite(1, true).unwrap();
        p.record(Collection::Bookmarks, "https://a.org/", "updated")
            .unwrap();
        assert_eq!(favorites()[0].title, "updated");
        p.favorite(1, false).unwrap();
        assert!(favorites().is_empty());
        assert_eq!(p.entries(Collection::Bookmarks, 0).unwrap().len(), 1);
    }
    #[test]
    fn migrate_v1_and_manage_lists() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE preferences(id INTEGER PRIMARY KEY,language TEXT,theme TEXT);
            INSERT INTO preferences VALUES(1,'en','light'); PRAGMA user_version=1;",
        )
        .unwrap();
        let p = Profile::init(db, Default::default()).unwrap();
        assert_eq!(p.read().unwrap().language, super::super::Language::En);
        for list in [Collection::History, Collection::Bookmarks] {
            p.record(list, "file:///C:/test", "test").unwrap();
            p.record(list, "https://example.org/", "first").unwrap();
            p.record(list, "https://example.org/", "second").unwrap();
            let rows = p.entries(list, 0).unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].title, "second");
            if list == Collection::Bookmarks {
                p.clear_history().unwrap();
                assert!(p.entries(Collection::History, 0).unwrap().is_empty());
            }
            p.remove(list, rows[0].id).unwrap();
            assert_eq!(p.entries(list, 0).unwrap().len(), rows.len() - 1);
        }
    }
}
