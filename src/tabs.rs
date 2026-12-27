use serde::{Deserialize, Serialize};

mod groups;
pub mod spaces;
pub mod split;
pub use groups::GroupAction;
use groups::{Group, Layout};
use split::Split;

pub type Id = u64;

#[derive(Serialize, Default)]
pub struct Tab {
    pub id: Id,
    pub title: String,
    pub url: String,
    pub pinned: bool,
    pub group: Option<Id>,
    pub back: bool,
    pub forward: bool,
    pub error: Option<&'static str>,
    pub audio: bool,
    pub muted: bool,
    pub sleeping: bool,
    pub loading: bool,
    /// The tab whose page opened this one and may still talk to it.
    #[serde(skip)]
    pub opener: Option<Id>,
    /// Page zoom in percent. Zero until the engine reports a change.
    pub zoom: u16,
}

#[derive(Serialize, Default)]
pub struct Tabs {
    pub items: Vec<Tab>,
    pub active: Id,
    pub split: Option<Split>,
    next: Id,
    groups: Vec<Group>,
    #[serde(skip)]
    next_group: Id,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Default, Debug)]
pub struct Session {
    urls: Vec<String>,
    active: usize,
    #[serde(default)]
    split: Option<Split>,
    #[serde(default)]
    pinned: usize,
    #[serde(default, deserialize_with = "groups::read_layout")]
    layout: Layout,
}

impl Tabs {
    pub fn session(&self) -> Session {
        Session {
            split: self.saved_split(),
            layout: self.group_layout(),
            pinned: self.items.partition_point(|tab| tab.pinned),
            urls: self.items.iter().map(|t| t.url.clone()).collect(),
            active: self
                .items
                .iter()
                .position(|t| t.id == self.active)
                .unwrap_or(0),
        }
    }
    pub fn restore(session: Session) -> Self {
        let mut tabs = Self::default();
        for (index, url) in session.urls.into_iter().enumerate() {
            let id = tabs.add();
            let tab = tabs.get_mut(id).unwrap();
            tab.pinned = index < session.pinned;
            if crate::navigation::allowed(&url) {
                tab.url = url;
            }
        }
        if tabs.items.is_empty() {
            tabs.add();
        }
        tabs.restore_groups(session.layout);
        tabs.active = tabs.items[session.active.min(tabs.items.len() - 1)].id;
        if let Some(split) = session.split {
            tabs.set_split(Some(split));
        }
        tabs
    }
    #[cfg(test)]
    pub fn active_url(&self) -> Option<&str> {
        self.items
            .iter()
            .find(|t| t.id == self.active && !t.url.is_empty())
            .map(|t| t.url.as_str())
    }
    pub fn add(&mut self) -> Id {
        self.split = None;
        self.next += 1;
        self.active = self.next;
        self.items.push(Tab {
            id: self.active,
            ..Tab::default()
        });
        self.active
    }
    /// Adds a tab with an address. In the background the view on screen stays as it is.
    pub fn open(&mut self, url: String, background: bool) -> Id {
        let (active, split) = (self.active, self.split.take());
        let id = self.add();
        if let Some(tab) = self.get_mut(id) {
            tab.url = url;
        }
        if background {
            self.active = active;
            self.split = split;
        }
        id
    }
    pub fn toggle_pin(&mut self) {
        let Some(index) = self.items.iter().position(|tab| tab.id == self.active) else {
            return;
        };
        let mut tab = self.items.remove(index);
        tab.pinned = !tab.pinned;
        tab.group = None;
        let boundary = self.items.partition_point(|t| t.pinned);
        self.items.insert(boundary, tab);
    }

    pub fn select(&mut self, id: Id) {
        if self.items.iter().any(|t| t.id == id) {
            self.active = id;
            self.check_split();
        }
    }
    pub fn close(&mut self, id: Id) {
        let Some(index) = self.items.iter().position(|t| t.id == id) else {
            return;
        };
        self.items.remove(index);
        self.drop_pane(id);
        if self.items.is_empty() {
            self.add();
        } else if self.active == id {
            self.active = self.items[index.min(self.items.len() - 1)].id;
            self.check_split();
        }
    }
    pub fn cycle(&mut self, step: isize) {
        if let Some(index) = self.items.iter().position(|t| t.id == self.active) {
            let next = (index as isize + step).rem_euclid(self.items.len() as isize);
            self.select(self.items[next as usize].id);
        }
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Tab> {
        self.items.iter_mut().find(|t| t.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinning_moves_the_active_tab_and_preserves_a_legacy_session() {
        let old = r#"{"urls":["https://a.org/","https://b.org/","https://c.org/"],"active":2}"#;
        let mut tabs = Tabs::restore(serde_json::from_str(old).unwrap());
        assert_eq!(tabs.session().pinned, 0);
        tabs.toggle_pin();
        assert_eq!(tabs.items[0].id, tabs.active);
        assert!(tabs.items[0].pinned);
        tabs.select(2);
        tabs.toggle_pin();
        let mut reopened = Tabs::restore(tabs.session());
        assert_eq!(reopened.session(), tabs.session());
        assert_eq!(reopened.active_url(), Some("https://b.org/"));
        reopened.toggle_pin();
        assert_eq!(reopened.session().pinned, 1);
        assert_eq!(reopened.items[0].url, "https://c.org/");
        reopened.close(reopened.items[0].id);
        assert_eq!(reopened.session().pinned, 0);
    }
    #[test]
    fn links_open_beside_the_current_view_or_replace_it() {
        let mut tabs = Tabs::default();
        for n in 1..=2 {
            tabs.open(format!("https://example.org/{n}"), false);
        }
        let split = r#"{"ids":[1,2],"rows":false,"weights":[1,1]}"#;
        tabs.set_split(serde_json::from_str(split).unwrap());
        let id = tabs.open("https://example.org/3".into(), true);
        assert_eq!((tabs.active, tabs.visible_ids()), (2, vec![1, 2]));
        assert_eq!(tabs.get_mut(id).unwrap().url, "https://example.org/3");
        let id = tabs.open("https://example.org/4".into(), false);
        assert_eq!((tabs.active, tabs.visible_ids()), (id, vec![id]));
    }
    #[test]
    fn invalid_restored_addresses_stay_blank() {
        let tabs = Tabs::restore(Session {
            urls: vec!["file:///C:/test".into(), "javascript:alert(1)".into()],
            active: 100,
            pinned: 0,
            ..Default::default()
        });
        assert!(tabs.items.iter().all(|t| t.url.is_empty()));
        assert_eq!(tabs.active, tabs.items[1].id);
    }
    #[test]
    fn close_switch_and_late_events() {
        let mut tabs = Tabs::default();
        let a = tabs.add();
        let b = tabs.add();
        let c = tabs.add();
        tabs.select(b);
        tabs.close(a);
        assert_eq!(tabs.active, b);
        tabs.cycle(-1);
        assert_eq!(tabs.active, c);
        tabs.close(c);
        tabs.select(c);
        assert_eq!(tabs.active, b);
        tabs.close(b);
        assert_eq!(tabs.items.len(), 1);
        assert!(tabs.active > c);
        assert!(tabs.get_mut(c).is_none());
    }
}
