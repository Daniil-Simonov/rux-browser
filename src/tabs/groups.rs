use super::{Id, Tabs};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;

const LIMIT: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    Green,
    Blue,
    Amber,
    Rose,
    Violet,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct Group {
    id: Id,
    name: String,
    color: Color,
    collapsed: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub(super) struct Layout {
    groups: Vec<Group>,
    membership: Vec<Option<Id>>,
}

// Metadata errors must not discard the URLs or the active tab of a valid session.
pub(super) fn read_layout<'de, D: Deserializer<'de>>(d: D) -> Result<Layout, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum GroupAction {
    Create { name: String, color: Color },
    Edit { id: Id, name: String, color: Color },
    Move { tab: Id, target: Option<Id> },
    Toggle { id: Id },
    Remove { id: Id },
}

fn valid(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 40 && !name.chars().any(char::is_control)
}

impl Tabs {
    pub(super) fn group_layout(&self) -> Layout {
        if self.groups.is_empty() {
            return Layout::default();
        }
        Layout {
            groups: self.groups.clone(),
            membership: self.items.iter().map(|t| t.group).collect(),
        }
    }

    pub(super) fn restore_groups(&mut self, layout: Layout) {
        if layout.groups.len() > LIMIT || layout.membership.len() != self.items.len() {
            return;
        }
        let mut ids = HashSet::new();
        for group in &layout.groups {
            if group.id == 0
                || group.id > u32::MAX as u64
                || !ids.insert(group.id)
                || !valid(group.name.trim())
            {
                return;
            }
        }
        let mut previous = None;
        for (tab, &member) in self.items.iter().zip(&layout.membership) {
            // Consume each ID once, at the beginning of its contiguous run.
            if let Some(id) = member
                && (tab.pinned || (previous != member && !ids.remove(&id)))
            {
                return;
            }
            previous = member;
        }
        for (tab, member) in self.items.iter_mut().zip(layout.membership) {
            tab.group = member;
        }
        self.next_group = layout.groups.iter().map(|g| g.id).max().unwrap_or_default();
        self.groups = layout.groups;
    }

    pub fn apply_group(&mut self, action: GroupAction) {
        use GroupAction::*;
        match action {
            Create { name, color }
                if self.next_group < u32::MAX as u64
                    && self.groups.len() < LIMIT
                    && valid(name.trim()) =>
            {
                self.next_group += 1;
                let id = self.next_group;
                self.groups.push(Group {
                    id,
                    name: name.trim().into(),
                    color,
                    collapsed: false,
                });
                self.move_to_group(self.active, Some(id));
            }
            Edit { id, name, color } if valid(name.trim()) => {
                if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
                    group.name = name.trim().into();
                    group.color = color;
                }
            }
            Toggle { id } => {
                if let Some(group) = self.groups.iter_mut().find(|g| g.id == id) {
                    group.collapsed = !group.collapsed;
                }
            }
            Remove { id } => {
                self.groups.retain(|g| g.id != id);
                for tab in &mut self.items {
                    if tab.group == Some(id) {
                        tab.group = None;
                    }
                }
            }
            Move { tab, target } => self.move_to_group(tab, target),
            _ => {}
        }
    }

    fn move_to_group(&mut self, tab: Id, target: Option<Id>) {
        if target.is_some_and(|id| !self.groups.iter().any(|g| g.id == id)) {
            return;
        }
        let Some(index) = self
            .items
            .iter()
            .position(|t| t.id == tab && !t.pinned && t.group != target)
        else {
            return;
        };
        let mut moved = self.items.remove(index);
        moved.group = target;
        let end = target
            .and_then(|id| self.items.iter().rposition(|t| t.group == Some(id)))
            .map_or(self.items.len(), |last| last + 1);
        self.items.insert(end, moved);
    }
}

#[cfg(test)]
mod tests {
    use super::{Color::*, GroupAction::*, *};
    use crate::tabs::Session;

    fn sample() -> Tabs {
        let legacy = r#"{"urls":["https://a.org/","https://b.org/","https://c.org/","https://d.org/"],"active":1,"pinned":1}"#;
        Tabs::restore(serde_json::from_str(legacy).unwrap())
    }

    #[test]
    fn move_edit_collapse_and_reopen() {
        let mut tabs = sample();
        tabs.apply_group(Create {
            name: " Первая ".into(),
            color: Green,
        });
        tabs.select(3);
        tabs.apply_group(Create {
            name: "B".into(),
            color: Blue,
        });
        tabs.apply_group(Move {
            tab: 4,
            target: Some(1),
        });
        tabs.apply_group(Move {
            tab: 2,
            target: Some(2),
        });
        tabs.apply_group(Edit {
            id: 2,
            name: "Работа".into(),
            color: Rose,
        });
        tabs.apply_group(Toggle { id: 2 });
        assert_eq!(
            tabs.items.iter().map(|t| t.id).collect::<Vec<_>>(),
            [1, 4, 3, 2]
        );
        assert_eq!(tabs.groups[0].name, "Первая");
        assert!(tabs.groups[1].collapsed);
        assert_eq!(tabs.groups[1].color, Rose);
        let saved = tabs.session();
        let data = serde_json::to_string(&saved).unwrap();
        let mut reopened = Tabs::restore(serde_json::from_str(&data).unwrap());
        assert_eq!(saved, reopened.session());
        assert_eq!(reopened.active_url(), Some("https://c.org/"));
        let message = r#"{"op":"group","action":{"kind":"remove","id":2}}"#;
        let crate::events::Command::Group { action } = serde_json::from_str(message).unwrap()
        else {
            panic!("expected a group command")
        };
        reopened.apply_group(action);
        assert_eq!(reopened.items.len(), 4);
        assert_eq!(reopened.items[2].group, None);
        assert_eq!(reopened.items[1].group, Some(1));
        reopened.apply_group(Create {
            name: "C".into(),
            color: Amber,
        });
        assert_eq!(reopened.groups.last().unwrap().id, 3);
    }

    #[test]
    fn pins_close_empty_and_invalid_actions() {
        let mut tabs = sample();
        tabs.apply_group(Create {
            name: "A".into(),
            color: Violet,
        });
        let before = tabs.session();
        tabs.apply_group(Move {
            tab: 1,
            target: Some(1),
        });
        tabs.apply_group(Move {
            tab: 2,
            target: Some(42),
        });
        tabs.apply_group(Create {
            name: " ".into(),
            color: Amber,
        });
        tabs.apply_group(Edit {
            id: 1,
            name: "a".repeat(41),
            color: Green,
        });
        tabs.apply_group(Remove { id: 999 });
        assert_eq!(before, tabs.session());
        tabs.toggle_pin();
        assert_eq!(tabs.items[1].group, None);
        assert_eq!(tabs.session().pinned, 2);
        tabs.toggle_pin();
        tabs.apply_group(Move {
            tab: 2,
            target: Some(1),
        });
        tabs.apply_group(Move {
            tab: 2,
            target: None,
        });
        assert_eq!(tabs.items.last().unwrap().group, None);
        tabs.apply_group(Move {
            tab: 2,
            target: Some(1),
        });
        tabs.close(2);
        assert_eq!(Tabs::restore(tabs.session()).groups, tabs.groups);
        assert_eq!(tabs.items.len(), 3);
    }

    #[test]
    fn corrupt_groups_preserve_other_session_fields() {
        let mut tabs = sample();
        tabs.apply_group(Create {
            name: "A".into(),
            color: Green,
        });
        let mut raw = serde_json::to_value(tabs.session()).unwrap();
        for bad in [
            vec![1, 0, 0, 0],
            vec![0, 1, 0, 1],
            vec![0, 2, 0, 0],
            vec![0],
        ] {
            raw["layout"]["membership"] = serde_json::json!(
                bad.into_iter()
                    .map(|id| (id != 0).then_some(id))
                    .collect::<Vec<_>>()
            );
            let session: Session = serde_json::from_value(raw.clone()).unwrap();
            let restored = Tabs::restore(session);
            assert!(restored.groups.is_empty());
            assert_eq!(tabs.active_url(), restored.active_url());
            assert!(restored.items[0].pinned);
        }
        raw["layout"]["groups"][0]["color"] = serde_json::json!("invalid");
        let restored = Tabs::restore(serde_json::from_value(raw).unwrap());
        assert_eq!(restored.items.len(), 4);
        assert!(restored.groups.is_empty());
    }
}
