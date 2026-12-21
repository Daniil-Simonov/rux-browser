use super::{Id, Session, Tab, Tabs, groups::Color};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Icon {
    Home,
    Book,
    Case,
    Star,
    Leaf,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Label {
    name: String,
    color: Color,
    icon: Icon,
}

impl Label {
    fn valid(&self) -> bool {
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 40
            && !self.name.chars().any(char::is_control)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged)]
pub enum Snapshot {
    Multi {
        current: usize,
        spaces: Vec<(Label, Session)>,
    },
    Legacy(Session),
}
impl Default for Snapshot {
    fn default() -> Self {
        Self::Legacy(Session::default())
    }
}

#[derive(Deserialize, Debug)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Create { label: Label },
    Rename { id: Id, label: Label },
    Select { id: Id },
    Move { tab: Id, target: Id },
    Remove { id: Id },
}

struct Space {
    id: Id,
    label: Label,
    tabs: Tabs,
}
pub struct Workspaces {
    items: Vec<Space>,
    current: usize,
    next_space: Id,
}
// Tab IDs are window-wide, including the hidden WebViews of inactive spaces.
// Move the allocation counter forward whenever another set becomes current.
impl Workspaces {
    pub fn restore(snapshot: Snapshot) -> Self {
        let home = Label {
            name: "Rux".into(),
            icon: Icon::Home,
            color: Color::Green,
        };
        let (current, stored) = match snapshot {
            Snapshot::Legacy(session) => (0, vec![(home.clone(), session)]),
            Snapshot::Multi { current, spaces } if !spaces.is_empty() => {
                (current.min(spaces.len() - 1), spaces)
            }
            _ => (0, vec![(home.clone(), Session::default())]),
        };
        let mut next = 0;
        let mut items = Vec::new();
        for (index, (label, session)) in stored.into_iter().enumerate() {
            let mut tabs = Tabs::restore(session);
            tabs.active += next;
            if let Some(split) = tabs.split.as_mut() {
                for id in &mut split.ids {
                    *id += next;
                }
            }
            for tab in &mut tabs.items {
                tab.id += next;
            }
            next += tabs.next;
            tabs.next = next;
            let label = if label.valid() { label } else { home.clone() };
            items.push(Space {
                id: index as Id + 1,
                label,
                tabs,
            });
        }
        items[current].tabs.next = next;
        Self {
            current,
            next_space: items.len() as Id,
            items,
        }
    }
    pub fn session(&self) -> Snapshot {
        Snapshot::Multi {
            current: self.current,
            spaces: self
                .items
                .iter()
                .map(|s| (s.label.clone(), s.tabs.session()))
                .collect(),
        }
    }
    pub fn view(&self) -> serde_json::Value {
        serde_json::json!({"current":self.items[self.current].id,
            "items":self.items.iter().map(|s|serde_json::json!({"id":s.id,"label":s.label,"count":s.tabs.items.len()})).collect::<Vec<_>>()})
    }
    pub fn tabs(&self) -> &Tabs {
        &self.items[self.current].tabs
    }
    pub fn tabs_mut(&mut self) -> &mut Tabs {
        &mut self.items[self.current].tabs
    }
    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut Tab> {
        self.items
            .iter_mut()
            .flat_map(|space| &mut space.tabs.items)
    }
    pub fn get_mut(&mut self, id: Id) -> Option<&mut Tab> {
        self.items
            .iter_mut()
            .find_map(|space| space.tabs.get_mut(id))
    }
    fn switch(&mut self, index: usize) {
        let next = self.tabs().next;
        self.current = index;
        self.tabs_mut().next = next;
    }
    pub fn cycle(&mut self, step: isize) {
        self.switch((self.current as isize + step).rem_euclid(self.items.len() as isize) as usize);
    }
    fn insert(&mut self, target: usize, mut tab: Tab) {
        tab.group = None;
        let items = &mut self.items[target].tabs.items;
        let index = if tab.pinned {
            items.partition_point(|t| t.pinned)
        } else {
            items.len()
        };
        items.insert(index, tab);
    }
    pub fn apply(&mut self, action: Action) {
        let index = |id| self.items.iter().position(|s| s.id == id);
        match action {
            Action::Create { label } if label.valid() && self.items.len() < 32 => {
                self.next_space += 1;
                self.items.push(Space {
                    id: self.next_space,
                    label,
                    tabs: Tabs::default(),
                });
                self.switch(self.items.len() - 1);
                self.tabs_mut().add();
            }
            Action::Rename { id, label } if label.valid() => {
                if let Some(i) = index(id) {
                    self.items[i].label = label;
                }
            }
            Action::Select { id } => {
                if let Some(i) = index(id) {
                    self.switch(i);
                }
            }
            Action::Move { tab, target } => {
                let Some(to) = index(target).filter(|i| *i != self.current) else {
                    return;
                };
                let tabs = self.tabs_mut();
                let Some(i) = tabs.items.iter().position(|t| t.id == tab) else {
                    return;
                };
                let moved = tabs.items.remove(i);
                tabs.drop_pane(tab);
                if tabs.items.is_empty() {
                    tabs.add();
                } else if tabs.active == tab {
                    tabs.active = tabs.items[i.min(tabs.items.len() - 1)].id;
                }
                tabs.check_split();
                self.insert(to, moved);
            }
            Action::Remove { id } if self.items.len() > 1 => {
                let Some(i) = index(id) else {
                    return;
                };
                let next = self.tabs().next;
                let removed = self.items.remove(i);
                if self.current > i || self.current == self.items.len() {
                    self.current -= 1;
                }
                self.tabs_mut().next = next;
                for tab in removed.tabs.items {
                    self.insert(self.current, tab);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn label(name: &str) -> Label {
        Label {
            name: name.into(),
            color: Color::Blue,
            icon: Icon::Book,
        }
    }
    #[test]
    fn move_pin_remove_and_reopen() {
        let old = r#"{"urls":["https://a.org/","https://b.org/"],"active":0,"pinned":1}"#;
        let mut s = Workspaces::restore(serde_json::from_str(old).unwrap());
        s.apply(Action::Create { label: label("B") });
        assert_eq!(s.tabs().active, 3);
        s.apply(Action::Rename {
            id: 2,
            label: label("Work"),
        });
        s.apply(Action::Select { id: 1 });
        s.apply(Action::Move { tab: 1, target: 2 });
        assert_eq!(s.tabs().active, 2);
        s.cycle(1);
        assert!(s.tabs().items[0].pinned);
        assert_eq!(s.tabs().active, 3);
        assert_eq!(s.tabs_mut().add(), 4);
        let snap = s.session();
        let mut restored =
            Workspaces::restore(serde_json::from_value(serde_json::json!(snap)).unwrap());
        assert_eq!(restored.session(), snap);
        assert_eq!(restored.get_mut(1).unwrap().url, "https://b.org/");
        restored.apply(Action::Remove { id: 2 });
        assert_eq!(restored.tabs().items.len(), 4);
        assert!(restored.tabs().items[0].pinned);
        assert_eq!(restored.tabs_mut().add(), 5);
    }
    #[test]
    fn last_tab_and_last_space_are_preserved() {
        let mut s = Workspaces::restore(Snapshot::default());
        s.apply(Action::Remove { id: 1 });
        s.apply(Action::Create { label: label("  ") });
        assert_eq!(s.items.len(), 1);
        s.apply(Action::Create { label: label("B") });
        s.apply(Action::Move { tab: 2, target: 1 });
        assert_eq!(s.tabs().active, 3);
        s.cycle(-1);
        assert_eq!(s.tabs().items.len(), 2);
        assert_eq!(s.tabs_mut().add(), 4);
    }
}
