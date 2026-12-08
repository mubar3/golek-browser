use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: usize,
    pub title: String,
    pub url: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub blocked_count: u64,
    pub is_pinned: bool,
    #[serde(default)]
    pub keep_alive: bool,
    #[serde(skip)]
    pub nav_history: Vec<String>,
    #[serde(skip)]
    pub nav_index: usize,
    #[serde(skip)]
    pub restoring_history: bool,
}

impl Tab {
    fn sync_nav_flags(&mut self) {
        self.can_go_back = self.nav_index > 0;
        self.can_go_forward = self.nav_index + 1 < self.nav_history.len();
    }

    pub fn record_navigation(&mut self, url: &str) {
        if self.restoring_history {
            self.restoring_history = false;
            self.url = url.to_string();
            if let Some(current) = self.nav_history.get_mut(self.nav_index) {
                *current = url.to_string();
            }
            self.sync_nav_flags();
            return;
        }
        if self.nav_history.is_empty() {
            self.nav_history.push(url.to_string());
            self.nav_index = 0;
        } else if self.nav_history.get(self.nav_index).map(|u| u.as_str()) != Some(url) {
            self.nav_history.truncate(self.nav_index + 1);
            self.nav_history.push(url.to_string());
            self.nav_index = self.nav_history.len() - 1;
        }
        self.url = url.to_string();
        self.sync_nav_flags();
    }

    pub fn step_back(&mut self) -> Option<String> {
        if self.nav_index == 0 {
            return None;
        }
        self.nav_index -= 1;
        let target = self.nav_history.get(self.nav_index)?.clone();
        self.url = target.clone();
        self.restoring_history = true;
        self.sync_nav_flags();
        Some(target)
    }

    pub fn step_forward(&mut self) -> Option<String> {
        if self.nav_index + 1 >= self.nav_history.len() {
            return None;
        }
        self.nav_index += 1;
        let target = self.nav_history.get(self.nav_index)?.clone();
        self.url = target.clone();
        self.restoring_history = true;
        self.sync_nav_flags();
        Some(target)
    }
}

pub struct TabManager {
    tabs: Vec<Tab>,
    active_id: usize,
    next_id: usize,
    closed_tabs: Vec<String>,
}

impl Default for TabManager {
    fn default() -> Self {
        Self::new("golek://newtab")
    }
}

impl TabManager {
    pub fn new(initial_url: &str) -> Self {
        let initial_tab = Tab {
            id: 1,
            title: "New Tab".to_string(),
            url: initial_url.to_string(),
            can_go_back: false,
            can_go_forward: false,
            blocked_count: 0,
            is_pinned: false,
            keep_alive: false,
            nav_history: vec![initial_url.to_string()],
            nav_index: 0,
            restoring_history: false,
        };
        Self {
            tabs: vec![initial_tab],
            active_id: 1,
            next_id: 2,
            closed_tabs: Vec::new(),
        }
    }

    pub fn new_tab(&mut self, url: &str) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let tab = Tab {
            id,
            title: "New Tab".to_string(),
            url: url.to_string(),
            can_go_back: false,
            can_go_forward: false,
            blocked_count: 0,
            is_pinned: false,
            keep_alive: false,
            nav_history: vec![url.to_string()],
            nav_index: 0,
            restoring_history: false,
        };
        self.tabs.push(tab);
        self.active_id = id;
        id
    }

    fn push_closed_tab(&mut self, url: String) {
        if url != "golek://newtab" {
            self.closed_tabs.push(url);
            if self.closed_tabs.len() > 50 {
                self.closed_tabs.remove(0);
            }
        }
    }

    pub fn clear_closed_tabs(&mut self) {
        self.closed_tabs.clear();
    }

    pub fn duplicate_tab(&mut self, id: usize) -> Option<usize> {
        let original = self.tabs.iter().find(|t| t.id == id)?.clone();
        let new_id = self.next_id;
        self.next_id += 1;

        let new_tab = Tab {
            id: new_id,
            title: original.title,
            url: original.url.clone(),
            can_go_back: false,
            can_go_forward: false,
            blocked_count: 0,
            is_pinned: false,
            keep_alive: false,
            nav_history: vec![original.url],
            nav_index: 0,
            restoring_history: false,
        };

        let insert_idx = if original.is_pinned {
            self.tabs.iter().position(|t| !t.is_pinned).unwrap_or(self.tabs.len())
        } else {
            self.tabs
                .iter()
                .position(|t| t.id == id)
                .map(|pos| pos + 1)
                .unwrap_or(self.tabs.len())
        };

        self.tabs.insert(insert_idx, new_tab);
        self.active_id = new_id;
        Some(new_id)
    }

    pub fn toggle_pin_tab(&mut self, id: usize) -> bool {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            let was_pinned = self.tabs[pos].is_pinned;
            self.tabs[pos].is_pinned = !was_pinned;
            let now_pinned = self.tabs[pos].is_pinned;

            let tab = self.tabs.remove(pos);
            if now_pinned {
                let first_unpinned = self.tabs.iter().position(|t| !t.is_pinned).unwrap_or(self.tabs.len());
                self.tabs.insert(first_unpinned, tab);
            } else {
                let last_pinned = self.tabs.iter().rposition(|t| t.is_pinned).map(|p| p + 1).unwrap_or(0);
                self.tabs.insert(last_pinned, tab);
            }
            now_pinned
        } else {
            false
        }
    }

    pub fn toggle_keep_alive(&mut self, id: usize) -> Option<bool> {
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        tab.keep_alive = !tab.keep_alive;
        Some(tab.keep_alive)
    }

    pub fn tab_by_id(&self, id: usize) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tab_by_id_mut(&mut self, id: usize) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn close_other_tabs(&mut self, keep_id: usize) {
        if self.tabs.iter().any(|t| t.id == keep_id) {
            let to_close: Vec<String> = self
                .tabs
                .iter()
                .filter(|t| t.id != keep_id && !t.is_pinned)
                .map(|t| t.url.clone())
                .collect();
            for url in to_close {
                self.push_closed_tab(url);
            }
            self.tabs.retain(|t| t.id == keep_id || t.is_pinned);
            self.active_id = keep_id;
        }
    }

    pub fn close_tabs_to_right(&mut self, id: usize) {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            let mut i = self.tabs.len();
            while i > pos + 1 {
                i -= 1;
                if !self.tabs[i].is_pinned {
                    let removed = self.tabs.remove(i);
                    self.push_closed_tab(removed.url);
                }
            }
            if !self.tabs.iter().any(|t| t.id == self.active_id) {
                self.active_id = id;
            }
        }
    }

    pub fn reopen_closed_tab(&mut self) -> Option<usize> {
        let url = self.closed_tabs.pop()?;
        Some(self.new_tab(&url))
    }

    pub fn reorder_tabs(&mut self, from_id: usize, to_id: usize) {
        if from_id == to_id {
            return;
        }
        let from_pos = self.tabs.iter().position(|t| t.id == from_id);
        let to_pos = self.tabs.iter().position(|t| t.id == to_id);

        if let (Some(fp), Some(tp)) = (from_pos, to_pos) {
            if self.tabs[fp].is_pinned != self.tabs[tp].is_pinned {
                return;
            }
            let tab = self.tabs.remove(fp);
            self.tabs.insert(tp, tab);
        }
    }

    pub fn next_tab(&mut self) -> usize {
        if self.tabs.is_empty() {
            return self.active_id;
        }
        let current_pos = self.tabs.iter().position(|t| t.id == self.active_id).unwrap_or(0);
        let next_pos = (current_pos + 1) % self.tabs.len();
        self.active_id = self.tabs[next_pos].id;
        self.active_id
    }

    pub fn prev_tab(&mut self) -> usize {
        if self.tabs.is_empty() {
            return self.active_id;
        }
        let current_pos = self.tabs.iter().position(|t| t.id == self.active_id).unwrap_or(0);
        let prev_pos = if current_pos == 0 {
            self.tabs.len() - 1
        } else {
            current_pos - 1
        };
        self.active_id = self.tabs[prev_pos].id;
        self.active_id
    }

    pub fn switch_to_index(&mut self, index: usize) -> Option<usize> {
        if index < self.tabs.len() {
            self.active_id = self.tabs[index].id;
            Some(self.active_id)
        } else {
            None
        }
    }

    pub fn close_tab(&mut self, id: usize) -> Option<usize> {
        if self.tabs.len() <= 1 {
            // Keep at least one tab open
            if let Some(tab) = self.tabs.first() {
                if tab.id != id {
                    return None;
                }
            } else {
                return None;
            }
            let old_url = self.tabs[0].url.clone();
            self.tabs[0].title = "New Tab".to_string();
            self.tabs[0].url = "golek://newtab".to_string();
            self.tabs[0].blocked_count = 0;
            self.tabs[0].is_pinned = false;
            self.tabs[0].keep_alive = false;
            self.tabs[0].can_go_back = false;
            self.tabs[0].can_go_forward = false;
            self.tabs[0].nav_history = vec!["golek://newtab".to_string()];
            self.tabs[0].nav_index = 0;
            self.tabs[0].restoring_history = false;
            self.push_closed_tab(old_url);
            return Some(self.active_id);
        }

        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            let removed = self.tabs.remove(pos);
            self.push_closed_tab(removed.url);
            if self.active_id == id {
                let new_active_index = if pos >= self.tabs.len() {
                    self.tabs.len() - 1
                } else {
                    pos
                };
                self.active_id = self.tabs[new_active_index].id;
            }
            Some(self.active_id)
        } else {
            None
        }
    }

    pub fn switch_tab(&mut self, id: usize) -> bool {
        if self.tabs.iter().any(|t| t.id == id) {
            self.active_id = id;
            true
        } else {
            false
        }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active_id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let active_id = self.active_id;
        self.tabs.iter_mut().find(|t| t.id == active_id)
    }

    pub fn active_id(&self) -> usize {
        self.active_id
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn get_tab_json_list(&self) -> Vec<serde_json::Value> {
        self.tabs
            .iter()
            .map(|t| {
                serde_json::json!({
                    "id": t.id,
                    "title": t.title,
                    "url": t.url,
                    "active": t.id == self.active_id,
                    "pinned": t.is_pinned,
                    "keep_alive": t.keep_alive,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tab_lifecycle() {
        let mut manager = TabManager::new("https://duckduckgo.com");
        assert_eq!(manager.tabs().len(), 1);
        assert_eq!(manager.active_id(), 1);

        let t2 = manager.new_tab("https://rust-lang.org");
        assert_eq!(manager.tabs().len(), 2);
        assert_eq!(manager.active_id(), t2);

        manager.switch_tab(1);
        assert_eq!(manager.active_id(), 1);

        manager.close_tab(t2);
        assert_eq!(manager.tabs().len(), 1);
        assert_eq!(manager.active_id(), 1);

        // Closing last remaining tab resets it rather than destroying it
        manager.close_tab(1);
        assert_eq!(manager.tabs().len(), 1);
        assert_eq!(manager.tabs()[0].url, "golek://newtab");
    }

    #[test]
    fn test_duplicate_tab() {
        let mut manager = TabManager::new("https://google.com");
        let dup = manager.duplicate_tab(1).expect("Failed to duplicate tab");
        assert_eq!(manager.tabs().len(), 2);
        assert_eq!(manager.active_id(), dup);
        assert_eq!(manager.active_tab().unwrap().url, "https://google.com");
    }

    #[test]
    fn test_pin_tab() {
        let mut manager = TabManager::new("https://page1.com");
        let t2 = manager.new_tab("https://page2.com");
        assert!(!manager.tabs()[0].is_pinned);

        // Pin t2
        let pinned = manager.toggle_pin_tab(t2);
        assert!(pinned);
        // t2 should now be at the front
        assert_eq!(manager.tabs()[0].id, t2);
        assert!(manager.tabs()[0].is_pinned);

        // Unpin t2
        let unpinned = manager.toggle_pin_tab(t2);
        assert!(!unpinned);
    }

    #[test]
    fn test_close_other_tabs() {
        let mut manager = TabManager::new("https://page1.com");
        let t2 = manager.new_tab("https://page2.com");
        let _t3 = manager.new_tab("https://page3.com");
        assert_eq!(manager.tabs().len(), 3);

        manager.close_other_tabs(t2);
        assert_eq!(manager.tabs().len(), 1);
        assert_eq!(manager.active_id(), t2);
    }

    #[test]
    fn test_reorder_tabs() {
        let mut manager = TabManager::new("https://page1.com");
        let t2 = manager.new_tab("https://page2.com");
        let t3 = manager.new_tab("https://page3.com");

        assert_eq!(manager.tabs()[0].id, 1);
        assert_eq!(manager.tabs()[1].id, t2);
        assert_eq!(manager.tabs()[2].id, t3);

        // Move t3 to first position
        manager.reorder_tabs(t3, 1);
        assert_eq!(manager.tabs()[0].id, t3);
        assert_eq!(manager.tabs()[1].id, 1);
        assert_eq!(manager.tabs()[2].id, t2);
    }

    #[test]
    fn test_cycle_tabs() {
        let mut manager = TabManager::new("https://page1.com");
        let t2 = manager.new_tab("https://page2.com");
        let t3 = manager.new_tab("https://page3.com");

        manager.switch_tab(1);
        assert_eq!(manager.next_tab(), t2);
        assert_eq!(manager.next_tab(), t3);
        assert_eq!(manager.next_tab(), 1);

        assert_eq!(manager.prev_tab(), t3);
        assert_eq!(manager.prev_tab(), t2);

        manager.switch_to_index(0);
        assert_eq!(manager.active_id(), 1);
    }

    #[test]
    fn test_close_tabs_to_right_and_reopen() {
        let mut manager = TabManager::new("https://tab1.com");
        let t2 = manager.new_tab("https://tab2.com");
        let _t3 = manager.new_tab("https://tab3.com");
        assert_eq!(manager.tabs().len(), 3);

        manager.close_tabs_to_right(t2);
        assert_eq!(manager.tabs().len(), 2);

        let reopened = manager.reopen_closed_tab().expect("Expected reopened tab");
        assert_eq!(manager.tabs().len(), 3);
        assert_eq!(manager.tabs().last().unwrap().id, reopened);
        assert_eq!(manager.tabs().last().unwrap().url, "https://tab3.com");
    }

    #[test]
    fn test_duplicate_pinned_tab_preserves_order() {
        let mut manager = TabManager::new("https://tab1.com");
        let t2 = manager.new_tab("https://tab2.com");
        let _t3 = manager.new_tab("https://tab3.com");

        manager.toggle_pin_tab(1);
        manager.toggle_pin_tab(t2);
        // Tabs should now be [1 (pinned), t2 (pinned), t3 (unpinned)]
        assert!(manager.tabs()[0].is_pinned);
        assert!(manager.tabs()[1].is_pinned);
        assert!(!manager.tabs()[2].is_pinned);

        // Duplicate the first pinned tab (1)
        let dup = manager.duplicate_tab(1).expect("Failed to duplicate tab 1");
        assert_eq!(manager.active_id(), dup);
        // Duplicated tab should be unpinned and positioned after pinned tabs (index 2)
        assert_eq!(manager.tabs()[0].is_pinned, true);
        assert_eq!(manager.tabs()[1].is_pinned, true);
        assert_eq!(manager.tabs()[2].id, dup);
        assert_eq!(manager.tabs()[2].is_pinned, false);
    }

    #[test]
    fn test_closed_tabs_cap() {
        let mut manager = TabManager::new("https://start.com");
        for i in 0..60 {
            let id = manager.new_tab(&format!("https://test{}.com", i));
            manager.close_tab(id);
        }
        assert!(manager.closed_tabs.len() <= 50);
        manager.clear_closed_tabs();
        assert_eq!(manager.closed_tabs.len(), 0);
    }

    #[test]
    fn test_toggle_keep_alive() {
        let mut manager = TabManager::new("https://youtube.com");
        assert!(!manager.tabs()[0].keep_alive);
        assert_eq!(manager.toggle_keep_alive(1), Some(true));
        assert!(manager.tabs()[0].keep_alive);
        assert_eq!(manager.toggle_keep_alive(1), Some(false));
        assert!(!manager.tabs()[0].keep_alive);
        assert_eq!(manager.toggle_keep_alive(999), None);
    }

    #[test]
    fn test_per_tab_back_forward_isolation() {
        let mut manager = TabManager::new("https://a1.com");
        manager.active_tab_mut().unwrap().record_navigation("https://a2.com");
        manager.active_tab_mut().unwrap().record_navigation("https://a3.com");
        assert!(manager.active_tab().unwrap().can_go_back);
        assert!(!manager.active_tab().unwrap().can_go_forward);

        let tab_b = manager.new_tab("https://b1.com");
        manager.active_tab_mut().unwrap().record_navigation("https://b2.com");
        assert_eq!(manager.active_id(), tab_b);

        // Switch back to Tab A and step back: must go to a2.com, never b1.com/b2.com
        assert!(manager.switch_tab(1));
        manager.active_tab_mut().unwrap().restoring_history = true;
        manager.active_tab_mut().unwrap().record_navigation("https://a3.com");
        assert_eq!(manager.active_tab_mut().unwrap().step_back().as_deref(), Some("https://a2.com"));
        manager.active_tab_mut().unwrap().record_navigation("https://a2.com");
        assert_eq!(manager.active_tab().unwrap().url, "https://a2.com");
        assert!(manager.active_tab().unwrap().can_go_back);
        assert!(manager.active_tab().unwrap().can_go_forward);

        // Step forward on Tab A returns to a3.com
        assert_eq!(manager.active_tab_mut().unwrap().step_forward().as_deref(), Some("https://a3.com"));
        manager.active_tab_mut().unwrap().record_navigation("https://a3.com");
        assert!(!manager.active_tab().unwrap().can_go_forward);
    }
}
