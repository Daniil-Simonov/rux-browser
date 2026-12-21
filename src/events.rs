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
    SetTheme {
        theme: crate::storage::Theme,
    },
    Colors {
        colors: crate::storage::Colors,
    },
    Theme,
    Language,
}

#[derive(Debug)]
pub enum Event {
    Command(Command),
    Changed(Id),
    PageFocus(Id),
    /// The user followed a link that asks for a new window.
    OpenTab {
        opener: Id,
        url: String,
        background: bool,
    },
    /// The address changed without loading a new document.
    InPage(Id),
    /// The site engine exited. Pages of this epoch are dead, later ones are not.
    EngineLost(u64),
    /// The panel stopped. `true` when its whole engine exited, not only the page.
    ShellLost(bool),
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
