use super::Profile;
use crate::navigation;
use rusqlite::{Result, params};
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
    created: i64,
}

pub const PAGE_SIZE: usize = 50;

impl Profile {
    pub fn record(&self, list: Collection, url: &str, title: &str) -> Result<()> {
        if !navigation::allowed(url) {
            return Ok(());
        }
        let sql = match list {
            Collection::History => "INSERT INTO visits(url,title) VALUES (?1,?2)",
            Collection::Bookmarks => {
                "INSERT INTO bookmarks(url,title) VALUES (?1,?2)
                ON CONFLICT(url) DO UPDATE SET title=excluded.title"
            }
        };
        self.db.execute(sql, params![url, title])?;
        Ok(())
    }

    pub fn entries(&self, list: Collection, page: u32) -> Result<Vec<Entry>> {
        let sql = match list {
            Collection::History => {
                "SELECT id,url,title,created FROM visits ORDER BY id DESC LIMIT ?1 OFFSET ?2"
            }
            Collection::Bookmarks => {
                "SELECT id,url,title,created FROM bookmarks ORDER BY id DESC LIMIT ?1 OFFSET ?2"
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
                    })
                },
            )?
            .collect()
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
            assert_eq!(rows.len(), if list == Collection::History { 2 } else { 1 });
            assert_eq!(rows[0].title, "second");
            p.remove(list, rows[0].id).unwrap();
            assert_eq!(p.entries(list, 0).unwrap().len(), rows.len() - 1);
        }
    }
}
