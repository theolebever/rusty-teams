//! Teams the user folded shut in the Teams list. Teams start expanded; the folded ones stay
//! folded across restarts, stored locally like the collapsed chat sections.

use std::collections::HashSet;

use store::Store;

use crate::Host;
use crate::app_state::{AppEvent, AppState};

const COLLAPSED_TEAMS_META_KEY: &str = "sidebar_collapsed_teams";

pub fn load_collapsed_teams(store: &Store) -> HashSet<String> {
    store
        .meta(COLLAPSED_TEAMS_META_KEY)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

fn save_collapsed_teams(store: &Store, collapsed_teams: &HashSet<String>) {
    let mut team_ids: Vec<&String> = collapsed_teams.iter().collect();
    team_ids.sort_unstable();
    let _ = store.set_meta(
        COLLAPSED_TEAMS_META_KEY,
        &serde_json::to_string(&team_ids).unwrap_or_default(),
    );
}

impl AppState {
    pub fn team_expanded(&self, team_id: &str) -> bool {
        !self.collapsed_teams.contains(team_id)
    }

    pub fn toggle_team_collapsed(&mut self, team_id: &str, cx: &mut dyn Host) {
        if !self.collapsed_teams.remove(team_id) {
            self.collapsed_teams.insert(team_id.to_owned());
        }
        self.teams_collapse_changed(cx);
    }

    pub fn collapse_teams(
        &mut self,
        team_ids: impl IntoIterator<Item = String>,
        cx: &mut dyn Host,
    ) {
        self.collapsed_teams.extend(team_ids);
        self.teams_collapse_changed(cx);
    }

    /// Opens the team that holds `channel_id`, so the selected channel shows in the list.
    pub fn expand_team_of(&mut self, channel_id: &str, cx: &mut dyn Host) {
        let team_id = self
            .sidebar
            .teams
            .iter()
            .find(|entry| {
                entry
                    .channels
                    .iter()
                    .any(|channel| channel.id == channel_id)
            })
            .map(|entry| entry.team.id.clone());
        if let Some(team_id) = team_id
            && self.collapsed_teams.remove(&team_id)
        {
            self.teams_collapse_changed(cx);
        }
    }

    fn teams_collapse_changed(&mut self, cx: &mut dyn Host) {
        save_collapsed_teams(&self.store, &self.collapsed_teams);
        cx.emit(AppEvent::Sidebar);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_teams_survive_a_restart() {
        let store = Store::open_in_memory().expect("in-memory store");
        assert!(load_collapsed_teams(&store).is_empty());
        save_collapsed_teams(&store, &HashSet::from(["b".to_owned(), "a".to_owned()]));
        assert_eq!(
            load_collapsed_teams(&store),
            HashSet::from(["a".to_owned(), "b".to_owned()])
        );
        let _ = store.set_meta(COLLAPSED_TEAMS_META_KEY, "garbage");
        assert!(load_collapsed_teams(&store).is_empty());
    }
}
