use super::{Id, Tabs};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Split {
    pub ids: Vec<Id>,
    pub rows: bool,
    weights: Vec<u8>,
}
impl Split {
    pub fn spans(&self, length: u32) -> Vec<(u32, u32)> {
        let total: u64 = self.weights.iter().map(|w| u64::from(*w)).sum();
        let mut start = 0;
        let mut prefix = 0;
        self.weights
            .iter()
            .map(|weight| {
                prefix += u64::from(*weight);
                let end = (prefix * u64::from(length) / total) as u32;
                let span = (start, end - start);
                start = end;
                span
            })
            .collect()
    }
}
impl Tabs {
    pub fn set_split(&mut self, split: Option<Split>) {
        if let Some(s) = &split {
            if !(2..=4).contains(&s.ids.len())
                || s.ids.len() != s.weights.len()
                || s.weights.iter().any(|w| !(1..=4).contains(w))
                || s.ids.iter().enumerate().any(|(i, id)| {
                    s.ids[..i].contains(id)
                        || !self
                            .items
                            .iter()
                            .any(|tab| tab.id == *id && !tab.url.is_empty())
                })
            {
                return;
            }
            if !s.ids.contains(&self.active) {
                self.active = s.ids[0];
            }
        }
        self.split = split;
    }
    pub(super) fn check_split(&mut self) {
        if self
            .split
            .as_ref()
            .is_some_and(|s| !s.ids.contains(&self.active))
        {
            self.split = None;
        }
    }
    pub(super) fn drop_pane(&mut self, id: Id) {
        if let Some(split) = &mut self.split
            && let Some(i) = split.ids.iter().position(|v| *v == id)
        {
            split.ids.remove(i);
            split.weights.remove(i);
            if split.ids.len() < 2 {
                self.split = None;
            }
        }
    }
    pub fn visible_ids(&self) -> Vec<Id> {
        self.split
            .as_ref()
            .map_or_else(|| vec![self.active], |s| s.ids.clone())
    }
    // A session stores 1-based positions. Runtime IDs are window-wide.
    pub(super) fn saved_split(&self) -> Option<Split> {
        let mut split = self.split.clone()?;
        for id in &mut split.ids {
            *id = self.items.iter().position(|tab| tab.id == *id)? as Id + 1;
        }
        Some(split)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_partition_and_validation() {
        let mut tabs = Tabs::default();
        for n in 1..=5 {
            let id = tabs.add();
            tabs.get_mut(id).unwrap().url = format!("https://example.org/{n}");
        }
        for ids in [vec![1], vec![2, 2], vec![2, 6], vec![1, 2, 3, 4, 5]] {
            tabs.set_split(Some(Split {
                weights: vec![1; ids.len()],
                ids,
                rows: true,
            }));
            assert!(tabs.split.is_none());
        }
        for count in 2..=4 {
            let split = Split {
                ids: (1..=count).collect(),
                weights: (1..=count as u8).collect(),
                rows: count == 3,
            };
            for length in [0, 1, 511, 1920] {
                let spans = split.spans(length);
                assert_eq!(spans.iter().map(|s| s.1).sum::<u32>(), length);
                assert!(spans.windows(2).all(|s| s[0].0 + s[0].1 == s[1].0));
            }
            tabs.set_split(Some(split));
            tabs.select(2);
            tabs.toggle_pin();
            let saved = tabs.session();
            assert_eq!(Tabs::restore(saved.clone()).session(), saved);
        }
        tabs.close(3);
        assert_eq!(tabs.visible_ids(), vec![1, 2, 4]);
        tabs.select(5);
        assert!(tabs.split.is_none());
    }
}
