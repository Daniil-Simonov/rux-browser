use super::{Colors, Profile};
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
    /// The user's own picture.
    Own,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabShape {
    Joined,
    Pill,
    Line,
}

/// What the user's own wallpaper is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Media {
    Still,
    /// An animated picture.
    Moving,
    Video,
}

/// How the user's own wallpaper fills the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    Cover,
    Contain,
    Fill,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    None,
    Mono,
    Sepia,
    Warm,
    Cold,
    Film,
}

/// Height of the search on the new tab.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    High,
    Middle,
    Low,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tiles {
    Small,
    Medium,
    Large,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Clock {
    Corner,
    Center,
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
    /// Another drawn wallpaper every day.
    pub daily: bool,
    /// Number of the saved picture, zero without one, and window colors taken from it.
    pub photo: u64,
    pub palette: Option<Colors>,
    /// Veil over the wallpaper in percent and its blur in pixels.
    pub dim: u8,
    pub blur: u8,
    /// Brightness and saturation in percent.
    pub bright: u16,
    pub vivid: u16,
    pub filter: Filter,
    pub media: Media,
    pub fit: Fit,
    /// The point that stays in sight, and the size around it, in percent.
    pub focus_x: u8,
    pub focus_y: u8,
    pub closer: u16,
    pub flip: bool,
    /// An animated picture or a video plays, a video at this speed in percent.
    pub motion: bool,
    pub speed: u16,
    pub tabs: TabShape,
    /// Width of the tab column.
    pub side_width: u16,
    pub logo: bool,
    pub place: Place,
    pub search_width: u16,
    pub tiles: Tiles,
    pub clock: Clock,
    pub seconds: bool,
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
    /// Block advertising and tracking, except on these sites.
    pub blocking: bool,
    pub unblocked: Vec<String>,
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
            daily: false,
            photo: 0,
            palette: None,
            dim: 0,
            blur: 0,
            bright: 100,
            vivid: 100,
            filter: Filter::None,
            media: Media::Still,
            fit: Fit::Cover,
            focus_x: 50,
            focus_y: 50,
            closer: 100,
            flip: false,
            motion: true,
            speed: 100,
            tabs: TabShape::Joined,
            side_width: 240,
            logo: true,
            place: Place::Middle,
            search_width: 680,
            tiles: Tiles::Medium,
            clock: Clock::Corner,
            seconds: false,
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
            blocking: true,
            unblocked: Vec::new(),
            translate: "ru".into(),
            updates: true,
        }
    }
}

impl Options {
    pub fn valid(&self) -> bool {
        (80..=150).contains(&self.size)
            && self.radius <= 20
            && self.palette.as_ref().is_none_or(Colors::valid)
            && self.dim <= 80
            && self.blur <= 40
            && (30..=170).contains(&self.bright)
            && self.vivid <= 200
            && self.focus_x <= 100
            && self.focus_y <= 100
            && (100..=300).contains(&self.closer)
            && (25..=200).contains(&self.speed)
            && (180..=400).contains(&self.side_width)
            && (480..=1000).contains(&self.search_width)
            && self.shown.len() <= 8
            && self.title.chars().count() <= 24
            && self.links.len() <= 12
            && self.links.iter().all(|link| {
                link.name.chars().count() <= 40 && crate::navigation::allowed(&link.url)
            })
            && (50..=200).contains(&self.page_zoom)
            && self.sleep <= 240
            && self.unblocked.len() <= 1000
            && self
                .unblocked
                .iter()
                .all(|site| !site.is_empty() && site.len() <= 253)
            && self.translate.len() == 2
            && self.translate.bytes().all(|b| b.is_ascii_lowercase())
    }

    /// Heights of the tab row and the toolbar match `--row` and `--tools` in style.css.
    pub fn header(&self) -> f64 {
        let (strip, tools) = if self.compact { (36., 42.) } else { (42., 48.) };
        if self.left { tools } else { strip + tools }
    }

    /// Width of the tab column, `--side` in the panel.
    pub fn side(&self) -> f64 {
        if self.left {
            f64::from(self.side_width)
        } else {
            0.
        }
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
            r#"{"dim":90}"#,
            r#"{"closer":20}"#,
            r#"{"filter":"url(x)"}"#,
            r#"{"sideWidth":20}"#,
            r##"{"palette":{"accent":"red","background":"#000000","panel":"#000000"}}"##,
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
