use super::Profile;
use rusqlite::{Result, params};
use std::collections::HashMap;

const LIMIT: u32 = 400;

/// Small pictures of sites as data addresses, by host.
impl Profile {
    pub fn icons(&self) -> Result<HashMap<String, String>> {
        self.db
            .prepare("SELECT host,data FROM icons")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }

    pub fn save_icon(&self, host: &str, data: &str) -> Result<()> {
        // A new row number keeps recently changed icons longer.
        self.db.execute(
            "INSERT OR REPLACE INTO icons(host,data) VALUES (?1,?2)",
            params![host, data],
        )?;
        self.db.execute(
            "DELETE FROM icons WHERE rowid NOT IN (SELECT rowid FROM icons ORDER BY rowid DESC LIMIT ?1)",
            [LIMIT],
        )?;
        Ok(())
    }

    /// Icons tell which sites were visited, so they go together with the history.
    pub fn clear_icons(&self) -> Result<()> {
        self.db.execute("DELETE FROM icons", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_replaced_limited_and_cleared() {
        let p = Profile::init(
            rusqlite::Connection::open_in_memory().unwrap(),
            Default::default(),
        )
        .unwrap();
        p.save_icon("a.org", "one").unwrap();
        p.save_icon("a.org", "two").unwrap();
        assert_eq!(p.icons().unwrap()["a.org"], "two");
        for n in 0..LIMIT {
            p.save_icon(&format!("{n}.org"), "x").unwrap();
        }
        let icons = p.icons().unwrap();
        assert_eq!(icons.len(), LIMIT as usize);
        assert!(!icons.contains_key("a.org"));
        p.clear_icons().unwrap();
        assert!(p.icons().unwrap().is_empty());
    }
}
