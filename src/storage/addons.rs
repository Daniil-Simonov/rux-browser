use super::Profile;
use crate::extensions::Extension;
use rusqlite::{Result, params};

impl Profile {
    pub fn extensions(&self) -> Result<Vec<Extension>> {
        self.db
            .prepare("SELECT id,name,version,folder FROM extensions ORDER BY name COLLATE NOCASE")?
            .query_map([], |row| {
                Ok(Extension {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    version: row.get(2)?,
                    folder: row.get(3)?,
                    enabled: None,
                    details: Default::default(),
                })
            })?
            .collect()
    }

    pub fn save_extension(&self, id: &str, name: &str, version: &str, folder: &str) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO extensions(id,name,version,folder) VALUES (?1,?2,?3,?4)",
            params![id, name, version, folder],
        )?;
        // The same folder under a new id is the same extension.
        self.db.execute(
            "DELETE FROM extensions WHERE folder=?1 AND id<>?2",
            params![folder, id],
        )?;
        Ok(())
    }

    pub fn remove_extension(&self, id: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM extensions WHERE id=?1", [id])?;
        Ok(())
    }
}
