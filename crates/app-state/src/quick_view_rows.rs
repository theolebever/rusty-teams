//! The rows of the Mentions, Drafts and Saved quick views, for every window.

use std::collections::HashMap;

use app_backend::format::{self, Zone};
use app_backend::ui_locale::tr;
use chrono::{DateTime, NaiveDate, Utc};
use store::Sidebar;
use teams_core::SavedMessage;

use crate::activity::{Entry, Kind};
use crate::app_state::{selection_for, selection_title};
use crate::local_previews::LocalPreview;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickRow {
    pub conversation_id: String,
    pub message_id: Option<String>,
    pub author_id: Option<String>,
    pub author: String,
    pub place: String,
    pub time: String,
    pub preview: String,
    pub saved: Option<SavedMessage>,
}

fn place_of(sidebar: &Sidebar, conversation_id: &str) -> Option<String> {
    selection_for(sidebar, conversation_id).map(|selection| selection_title(sidebar, &selection))
}

fn time_label(time: DateTime<Utc>, today: NaiveDate, offset: Zone) -> String {
    format::list_time_label(time, today, offset)
}

pub fn mention_rows(
    entries: &[Entry],
    sidebar: &Sidebar,
    today: NaiveDate,
    offset: Zone,
) -> Vec<QuickRow> {
    let mut mentions: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.kind == Kind::Mention)
        .collect();
    mentions.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    mentions
        .into_iter()
        .map(|entry| {
            let actor = entry.actors.first();
            QuickRow {
                conversation_id: entry.conversation_id.clone(),
                message_id: Some(entry.message_id.clone()).filter(|id| !id.is_empty()),
                author_id: actor.and_then(|actor| actor.user_id.clone()),
                author: actor
                    .map(|actor| actor.name.clone())
                    .unwrap_or_else(|| tr("quick_view.unknown_author")),
                place: place_of(sidebar, &entry.conversation_id)
                    .or_else(|| entry.source_label.clone())
                    .unwrap_or_default(),
                time: time_label(entry.updated_at, today, offset),
                preview: entry.preview.clone(),
                saved: None,
            }
        })
        .collect()
}

pub fn draft_rows(previews: &HashMap<String, LocalPreview>, sidebar: &Sidebar) -> Vec<QuickRow> {
    let mut rows: Vec<QuickRow> = previews
        .iter()
        .filter_map(|(conversation_id, preview)| {
            let LocalPreview::Draft(text) = preview else {
                return None;
            };
            let place = place_of(sidebar, conversation_id)?;
            Some(QuickRow {
                conversation_id: conversation_id.clone(),
                message_id: None,
                author_id: None,
                author: place.clone(),
                place: String::new(),
                time: String::new(),
                preview: text.clone(),
                saved: None,
            })
        })
        .collect();
    rows.sort_by_cached_key(|row| store::name_sort_key(&row.author));
    rows
}

pub fn saved_rows(
    items: &[SavedMessage],
    sidebar: &Sidebar,
    today: NaiveDate,
    offset: Zone,
) -> Vec<QuickRow> {
    items
        .iter()
        .map(|item| QuickRow {
            conversation_id: item.conversation_id.clone(),
            message_id: Some(item.message_id.clone()),
            author_id: item.author_id.clone(),
            author: item
                .author_name
                .clone()
                .unwrap_or_else(|| tr("quick_view.unknown_author")),
            place: place_of(sidebar, &item.conversation_id)
                .or_else(|| item.topic.clone())
                .unwrap_or_default(),
            time: time_label(item.saved_at, today, offset),
            preview: item.preview.clone(),
            saved: Some(item.clone()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::{FixedOffset, NaiveDate, TimeZone, Utc};
    use store::Sidebar;

    use super::{draft_rows, mention_rows};
    use crate::activity::{Actor, Entry, Kind};
    use crate::local_previews::LocalPreview;

    fn entry(id: &str, kind: Kind, minute: u32) -> Entry {
        Entry {
            id: id.to_owned(),
            conversation_id: "19:chat".to_owned(),
            kind,
            message_id: format!("m-{id}"),
            actors: vec![Actor {
                user_id: Some("ada".to_owned()),
                name: "Ada".to_owned(),
            }],
            preview: "@Dana look".to_owned(),
            updated_at: Utc.with_ymd_and_hms(2026, 11, 8, 9, minute, 0).unwrap(),
            ..Entry::default()
        }
    }

    #[test]
    fn mentions_list_only_mentions_newest_first() {
        let entries = [
            entry("a", Kind::Mention, 1),
            entry("b", Kind::Reaction, 2),
            entry("c", Kind::Mention, 3),
        ];
        let offset = FixedOffset::east_opt(0).unwrap().into();
        let today = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        let rows = mention_rows(&entries, &Sidebar::default(), today, offset);
        let ids: Vec<_> = rows
            .iter()
            .map(|row| row.message_id.clone().unwrap())
            .collect();
        assert_eq!(ids, ["m-c", "m-a"]);
        assert_eq!(rows[0].author, "Ada");
    }

    #[test]
    fn drafts_skip_unsent_and_unknown_conversations() {
        let previews = HashMap::from([
            ("19:gone".to_owned(), LocalPreview::Draft("lost".to_owned())),
            ("19:chat".to_owned(), LocalPreview::NotSent),
        ]);
        assert!(draft_rows(&previews, &Sidebar::default()).is_empty());
    }
}
