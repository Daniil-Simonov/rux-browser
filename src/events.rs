use crate::tabs::Id;
use serde::Deserialize;
use tao::event_loop::EventLoopProxy;

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum Command {
    Ready,
    Dashboard {
        save: Option<crate::storage::Dashboard>,
    },
    Settings,
    Downloads,
    Decide {
        id: u64,
        accept: bool,
    },
    Reveal {
        id: u64,
    },
    SetSearch {
        engine: crate::navigation::Search,
    },
    SetRestore {
        enabled: bool,
    },
    Library {
        list: crate::storage::Collection,
        page: u32,
    },
    ClearHistory,
    RemoveEntry {
        id: i64,
    },
    Bookmark,
    Favorite {
        id: i64,
        enabled: bool,
    },
    TogglePin,
    Groups,
    Palette,
    SplitPanel,
    SetSplit {
        split: Option<crate::tabs::split::Split>,
    },
    Spaces,
    Workspace {
        action: crate::tabs::spaces::Action,
    },
    CycleSpace {
        step: i8,
    },
    Find {
        query: String,
    },
    Group {
        action: crate::tabs::GroupAction,
    },
    Dismiss,
    New,
    Close {
        id: Id,
    },
    Select {
        id: Id,
    },
    /// Navigate in a new tab. The tab appears only for a valid address.
    OpenNew {
        value: String,
    },
    Navigate {
        value: String,
    },
    Back,
    Forward,
    Reload,
    Focus,
    Next,
    Previous,
    CloseActive,
    /// Opens the last closed tab again.
    Reopen,
    /// Tab by its place in the strip, counted from zero. The last one for 8.
    Place {
        index: usize,
    },
    Mute {
        id: Id,
    },
    /// 1 zooms in, -1 zooms out, 0 returns to 100%.
    Zoom {
        step: i8,
    },
    Fullscreen,
    /// Shows the video of the page above other windows.
    Pip,
    /// Opens the list of extensions.
    Extensions,
    Extension {
        action: crate::extensions::Action,
    },
    Stop,
    Window {
        action: WindowAction,
    },
    /// Opens or closes the main menu below the point.
    Menu {
        x: f64,
        y: f64,
    },
    /// Shows suggestions below an address field. No rows hide them.
    Suggest {
        x: f64,
        y: f64,
        width: f64,
        rows: Vec<Suggestion>,
        selected: Option<usize>,
    },
    /// A suggestion was clicked.
    Pick {
        index: usize,
    },
    PopupSize {
        height: f64,
    },
    /// The menu lost the focus.
    PopupBlur,
    Options {
        options: crate::storage::Options,
    },
    ClearPasswords,
    /// Opens or closes the line about blocked advertising.
    Guard,
    /// Turns the blocking off or on for the site of the active tab.
    GuardSite,
    /// Turns the blocking off or on everywhere.
    GuardAll,
    /// Loads the filter lists again.
    GuardLists,
    /// The answer to the question of a site. `None` closes it, the site may ask again.
    Permit {
        ids: Vec<u64>,
        allow: Option<bool>,
    },
    /// Changes a remembered answer. `None` forgets it.
    SetRight {
        origin: String,
        kind: crate::permissions::Kind,
        allow: Option<bool>,
    },
    /// Chooses the user's own wallpaper, or deletes it.
    Photo {
        remove: bool,
    },
    /// Opens a translated copy of the page in a new tab.
    Translate,
    /// Looks for a new version, or downloads the one that was found.
    Update,
    /// Closes Rux and starts the new version.
    Restart,
    SetTheme {
        theme: crate::storage::Theme,
    },
    Colors {
        colors: crate::storage::Colors,
    },
    Theme,
    Language,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowAction {
    Minimize,
    Maximize,
    Close,
    /// Resize by the upper edge, which the panel covers.
    Edge,
}

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Suggestion {
    kind: String,
    title: String,
    detail: String,
    url: String,
}

#[derive(Debug)]
pub enum Event {
    Command(Command),
    Changed(Id),
    PageFocus(Id),
    /// The user sent a link to a background tab.
    OpenTab {
        opener: Id,
        url: String,
    },
    /// A page opened a window and stays connected with it. The request waits in `Windows`.
    OpenWindow,
    /// The page of a tab closed itself.
    CloseWindow(Id),
    /// The number of blocked requests has changed.
    Blocked,
    /// Filter lists are loaded and ready, or there are none.
    Rules(Option<Box<crate::guard::Rules>>),
    /// A site waits for a permission.
    Asked,
    /// Remembered answers to the sites.
    Rights(Vec<crate::permissions::Right>),
    RightsChanged,
    /// The address changed without loading a new document.
    InPage(Id),
    /// The site engine exited. Pages of this epoch are dead, later ones are not.
    EngineLost(u64),
    /// The panel stopped. `true` when its whole engine exited, not only the page.
    ShellLost(bool),
    Audio(Id, bool),
    Loading(Id, bool),
    /// Address of the page and its icon as a data address.
    Icon(String, String),
    /// An extension is unpacked and waits for consent.
    ExtensionReady(Result<crate::extensions::Package, &'static str>),
    /// The engine loaded an extension and gave it an id.
    ExtensionAdded(crate::extensions::Package, Option<String>),
    /// Ids of the loaded extensions and whether they are on.
    ExtensionList(Vec<(String, bool)>),
    ExtensionChanged,
    ExtensionRemoved(String, bool),
    /// A page of an extension told its size, or `None` when it closed itself.
    ExtensionPage(Option<(f64, f64)>),
    /// The view with the menu and suggestions stopped.
    PopupLost,
    Zoomed(Id, u16),
    /// The page shows a video or another element on the whole screen.
    Video(Id, bool),
    /// Time to look for background pages that can sleep.
    Tick,
    /// The user chose translation in the page menu. The text is empty for the whole page.
    Translate(Id, String),
    PasswordsCleared(bool),
    Checked(Result<Option<crate::update::Release>, String>),
    Installed(Result<(), String>),
    Transfer,
    Matches(serde_json::Value),
    Visited(String, String),
    Title(Id, String),
    Status(Id, Option<&'static str>),
}

pub type Proxy = EventLoopProxy<Event>;
pub fn post(proxy: &Proxy, event: Event) {
    // A closed event loop no longer owns any tabs.
    let _ = proxy.send_event(event);
}
