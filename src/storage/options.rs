use super::Profile;
use rusqlite::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Font {
    System,
    Rounded,
    Serif,
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
    Dots,
    Grid,
    Lines,
    Glow,
    Plain,
    // Wallpapers from ui/scenes.js.
    Dusk,
    Aurora,
    Forest,
    Sakura,
    Lighthouse,
    Winter,
    City,
    Dunes,
}

/// Toolbar buttons that can be shown or hidden. Every one of them is also in the menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Spaces,
    Split,
    Groups,
    Pin,
    Bookmark,
    Translate,
    Theme,
    Language,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Link {
    pub name: String,
    pub url: String,
}

/// Look and behaviour chosen in the settings. Fields missing in an older profile get defaults.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// Tabs in a column on the left instead of the row above.
    pub left: bool,
    pub compact: bool,
    /// Size of the panel in percent.
    pub size: u16,
    /// Corner radius of the panel elements in pixels.
    pub radius: u8,
    pub font: Font,
    pub backdrop: Backdrop,
    /// Color the window to match the wallpaper while the theme is the system one.
    pub tint: bool,
    /// Extra buttons. Everything else is in the menu.
    pub shown: Vec<Part>,
    /// Heading of the start page.
    pub title: String,
    pub links: Vec<Link>,
    /// Zoom of newly opened pages in percent.
    pub page_zoom: u16,
    /// Minutes before a page out of sight falls asleep. Zero turns it off.
    pub sleep: u16,
    pub passwords: bool,
    /// Language to translate into.
    pub translate: String,
    /// Look for a new version when Rux starts.
    pub updates: bool,
}

impl Default for Options {
    fn default() -> Self {
        let link = |name: &str, url: &str| Link {
            name: name.into(),
            url: url.into(),
        };
        Self {
            left: false,
            compact: false,
            size: 100,
            radius: 10,
            font: Font::System,
            backdrop: Backdrop::Dusk,
            tint: true,
            shown: vec![Part::Bookmark, Part::Translate],
            title: "Rux".into(),
            links: vec![
                link("YouTube", "https://www.youtube.com/"),
                link("VK", "https://vk.com/"),
                link("Telegram", "https://web.telegram.org/"),
                link("GitHub", "https://github.com/"),
                link("Wikipedia", "https://www.wikipedia.org/"),
            ],
            page_zoom: 100,
            sleep: 10,
            passwords: true,
            translate: "ru".into(),
            updates: true,
        }
    }
}

impl Options {
    pub fn valid(&self) -> bool {
        (80..=150).contains(&self.size)
            && self.radius <= 20
            && self.shown.len() <= 8
            && self.title.chars().count() <= 24
            && self.links.len() <= 12
            && self.links.iter().all(|link| {
                link.name.chars().count() <= 40 && crate::navigation::allowed(&link.url)
            })
            && (50..=200).contains(&self.page_zoom)
            && self.sleep <= 240
            && self.translate.len() == 2
            && self.translate.bytes().all(|b| b.is_ascii_lowercase())
    }

    /// Heights of the tab row and the toolbar match `--row` and `--tools` in options.css.
    pub fn header(&self) -> f64 {
        let (strip, tools) = if self.compact { (36., 42.) } else { (42., 48.) };
        if self.left { tools } else { strip + tools }
    }

    /// Width of the tab column, `--side` in options.css.
    pub fn side(&self) -> f64 {
        if self.left { 240. } else { 0. }
    }

    pub fn scale(&self) -> f64 {
        f64::from(self.size) / 100.
    }
}

impl Profile {
    pub fn options(&self) -> Result<Options> {
        let raw: Option<String> =
            self.db
                .query_row("SELECT options FROM preferences WHERE id=1", [], |row| {
                    row.get(0)
                })?;
        Ok(raw
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .filter(Options::valid)
            .unwrap_or_default())
    }

    pub fn save_options(&self, options: &Options) -> Result<()> {
        self.db.execute(
            "UPDATE preferences SET options=?1 WHERE id=1",
            [serde_json::json!(options).to_string()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn options_round_trip_and_bad_values_fall_back() {
        let p = Profile::init(
            rusqlite::Connection::open_in_memory().unwrap(),
            PathBuf::new(),
        )
        .unwrap();
        assert_eq!(p.options().unwrap(), Options::default());
        let next = Options {
            left: true,
            size: 120,
            shown: vec![Part::Split],
            ..Options::default()
        };
        assert!(next.valid());
        p.save_options(&next).unwrap();
        assert_eq!(p.options().unwrap(), next);
        for bad in [
            r#"{"size":10}"#,
            r#"{"links":[{"name":"x","url":"javascript:alert(1)"}]}"#,
            r#"{"translate":"r&"}"#,
            r#"{"font":"other"}"#,
            "{",
        ] {
            p.db.execute("UPDATE preferences SET options=?1", [bad])
                .unwrap();
            assert_eq!(p.options().unwrap(), Options::default(), "{bad}");
        }
        // A profile of an earlier version has only some of the fields.
        p.db.execute("UPDATE preferences SET options='{\"left\":true}'", [])
            .unwrap();
        assert!(p.options().unwrap().left);
        assert!(p.options().unwrap().passwords);
    }
}
