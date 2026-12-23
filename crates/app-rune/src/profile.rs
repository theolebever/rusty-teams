//! The profile card: photo, name, job title, presence, status message, actions and contact
//! details of one person (`crates/app/src/views/profile_card.rs`). Any view opens it with
//! `profile::open(s, user_id, name)`; the card shows what is known at once and fills in when the
//! directory answers.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use app_backend::schemes::active_palette;
use chrono::Utc;
use rune::*;
use state::profile_model::{self, ContactKind};
use teams_core::PersonProfile;

use crate::avatar::{person, rgb};
use crate::screens::{self, Screen};
use crate::types::Actions;
use crate::ui::{UiState, text, ts};

const CARD_WIDTH: f32 = 340.0;

enum Entry {
    Loading,
    Ready(Box<PersonProfile>, Instant),
    Failed(String),
}

#[derive(Default)]
pub struct State {
    pub followed: Vec<state::presence_follow::FollowedPerson>,
    history: Vec<(String, String)>,
    open: Option<(String, String)>,
    entries: HashMap<String, Entry>,
    in_flight: HashSet<String>,
    /// A chat created for a person, waiting for the window loop to select it (it needs a `Tx`).
    pub chat_request: Option<String>,
    pub reply_focus: bool,
    pub read_requests: Vec<String>,
}

impl State {
    pub fn loaded(&mut self, user_id: String, result: Result<PersonProfile, String>) {
        // A failed refresh keeps a profile that was already shown.
        self.in_flight.remove(&user_id);
        match result {
            Ok(profile) => {
                self.entries
                    .insert(user_id, Entry::Ready(Box::new(profile), Instant::now()));
            }
            Err(_) if matches!(self.entries.get(&user_id), Some(Entry::Ready(..))) => {}
            Err(error) => {
                self.entries.insert(user_id, Entry::Failed(error));
            }
        }
    }
}

fn load<A: Actions>(s: &mut UiState<A>, user_id: &str) {
    let stale = matches!(s.profile.entries.get(user_id), Some(Entry::Ready(_, fetched_at)) if profile_model::is_stale(*fetched_at, Instant::now()));
    let missing_or_failed = matches!(
        s.profile.entries.get(user_id),
        None | Some(Entry::Failed(_))
    );
    if (stale || missing_or_failed) && s.profile.in_flight.insert(user_id.to_owned()) {
        if missing_or_failed {
            s.profile.entries.insert(user_id.to_owned(), Entry::Loading);
        }
        s.actions.load_profile(user_id);
    }
}

/// Opens the card for `user_id`; `name` is shown until the profile arrives.
pub fn open<A: Actions>(s: &mut UiState<A>, user_id: &str, name: &str) {
    s.profile.history.clear();
    s.profile.open = Some((user_id.to_owned(), name.to_owned()));
    load(s, user_id);
}

fn visit<A: Actions>(s: &mut UiState<A>, user_id: &str, name: &str) {
    let previous = s.profile.open.clone();
    let history = std::mem::take(&mut s.profile.history);
    open(s, user_id, name);
    s.profile.history = history;
    if let Some(previous) = previous {
        s.profile.history.push(previous);
    }
}

fn back<A: Actions>(s: &mut UiState<A>) {
    if let Some((id, name)) = s.profile.history.pop() {
        s.profile.open = Some((id.clone(), name));
        load(s, &id);
    }
}

/// Makes `target` open the profile card of `user_id` when pressed; unchanged without an id.
pub fn link<A: Actions + 'static>(
    target: El,
    key: String,
    user_id: Option<&str>,
    name: &str,
) -> El {
    let Some(user_id) = user_id else {
        return target;
    };
    let (user_id, name) = (user_id.to_owned(), name.to_owned());
    row()
        .key(key)
        .on_press(move |s: &mut UiState<A>| open(s, &user_id, &name))
        .child(target)
}

/// The other person of a 1:1 chat: its details carry their id as the avatar and no group faces.
pub fn direct_user<'a, A: Actions>(s: &'a UiState<A>, chat_id: &str) -> Option<&'a str> {
    let details = s.details.get(chat_id)?;
    details
        .avatar_id
        .as_deref()
        .filter(|_| details.group.is_empty())
}

/// An existing 1:1 chat with `user_id`, found through the chat details.
fn direct_chat<A: Actions>(s: &UiState<A>, user_id: &str) -> Option<String> {
    s.details
        .iter()
        .find(|(_, details)| {
            details.avatar_id.as_deref() == Some(user_id) && details.group.is_empty()
        })
        .map(|(id, _)| id.clone())
}

fn field(label: &str, value: &str) -> El {
    let palette = active_palette();
    col()
        .child(
            text(label.to_owned())
                .font(ts(11.0, 400.0))
                .color(rgb(palette.text_muted)),
        )
        .child(
            text(value.to_owned())
                .font(ts(13.0, 400.0))
                .color(rgb(palette.foreground))
                .wrap(),
        )
}

/// The card with its scrim, for the root of the window.
pub fn layer<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    let (user_id, name) = s.profile.open.as_ref()?;
    let palette = active_palette();
    let entry = s.profile.entries.get(user_id);
    let profile = match entry {
        Some(Entry::Ready(profile, _)) => Some(profile.as_ref()),
        _ => None,
    };
    let title = profile
        .and_then(|p| p.display_name.clone())
        .unwrap_or_else(|| name.clone());
    let status = direct_chat(s, user_id)
        .and_then(|id| s.details.get(&id)?.presence)
        .filter(|p| crate::avatar::presence_kind(*p).is_some())
        .or_else(|| {
            Some(teams_core::Presence {
                availability: profile?.availability?,
                activity: None,
            })
        });
    let is_me = s.own.me.as_ref().is_some_and(|me| &me.user_id == user_id);
    let presence = status.and_then(crate::avatar::presence_kind);

    let mut lines = col().grow(1.0).min_w(0.0).gap(2.0).child(
        text(title.clone())
            .key("profile-name")
            .font(ts(18.0, 600.0))
            .color(rgb(palette.foreground))
            .wrap(),
    );
    if let Some(job) = profile
        .and_then(|p| p.job_title.clone())
        .filter(|job| !job.is_empty())
    {
        lines = lines.child(
            text(job)
                .key("profile-job")
                .font(ts(13.0, 400.0))
                .color(rgb(palette.text_soft))
                .wrap(),
        );
    }
    let local = profile.and_then(|p| profile_model::local_time_label(p, Utc::now()));
    let status_line = profile_model::status_line(
        &status
            .map(crate::avatar::presence_label)
            .unwrap_or_default(),
        local.as_deref(),
    );
    if !status_line.is_empty() {
        lines = lines.child(
            text(status_line)
                .key("profile-presence")
                .font(ts(12.0, 400.0))
                .color(rgb(palette.text_muted)),
        );
    }

    let mut card = col()
        .key("profile-card")
        .w(CARD_WIDTH)
        .padding(20.0)
        .gap(14.0)
        .radius(12.0)
        .fill(rgb(palette.popup))
        .border(1.0, rgb(palette.border))
        .role("dialog")
        .label("Profile")
        .modal(true, |s: &mut UiState<A>| s.profile.open = None)
        .children((!s.profile.history.is_empty()).then(|| {
            crate::controls::icon_button::<A>(
                "profile-back",
                "keyboard_arrow_left",
                "Back",
                false,
                |s: &mut UiState<A>, _| back(s),
            )
        }))
        .child(
            row()
                .w_full()
                .gap(14.0)
                .center_y()
                .child(person(s, &title, Some(user_id), 64.0, presence))
                .child(lines),
        );

    if let Some(note) = profile.and_then(profile_model::status_box) {
        card = card.child(
            row()
                .key("profile-note")
                .w_full()
                .padding(10.0)
                .radius(8.0)
                .fill(rgb(palette.surface))
                .child(
                    text(note.text)
                        .font(ts(13.0, 400.0))
                        .color(rgb(palette.text_soft))
                        .wrap(),
                ),
        );
    }

    let contacts = profile.map(profile_model::contact_rows).unwrap_or_default();
    let mut actions = row().w_full().gap(8.0).wrap();
    if !is_me {
        let (follow_id, follow_name) = (user_id.clone(), title.clone());
        let following = s
            .profile
            .followed
            .iter()
            .any(|person| person.user_id == *user_id);
        actions = actions.child(crate::controls::button::<A>(
            "profile-follow",
            &if following {
                state::presence_follow::turn_off_notifications()
            } else {
                state::presence_follow::notify_when_available()
            },
            crate::controls::Variant::Secondary,
            crate::controls::Size::Md,
            move |s: &mut UiState<A>, _| {
                s.actions
                    .follow_presence(&follow_id, &follow_name, !following);
            },
        ));
        let (chat_id, call_id, call_name) = (user_id.clone(), user_id.clone(), title.clone());
        actions = actions
            .child(crate::controls::button_with_help::<A>(
                "profile-chat",
                "Chat",
                "Start a chat with this person",
                crate::controls::Variant::Primary,
                crate::controls::Size::Md,
                move |s: &mut UiState<A>, tx| {
                    s.profile.open = None;
                    match direct_chat(s, &chat_id) {
                        Some(id) => {
                            screens::navigate(s, Screen::Chat);
                            crate::ui::open_chat(s, &id, tx);
                        }
                        None => s.actions.open_direct(&chat_id),
                    }
                },
            ))
            .child(crate::controls::button_with_help::<A>(
                "profile-call",
                "Call",
                "Call this person",
                crate::controls::Variant::Secondary,
                crate::controls::Size::Md,
                move |s: &mut UiState<A>, _| {
                    s.profile.open = None;
                    s.actions.call_person(&call_id, &call_name);
                },
            ));
    }
    if let Some(email) = contacts.iter().find(|row| row.kind == ContactKind::Email) {
        let address = profile_model::mailto_url(&email.value);
        let copied = email.value.clone();
        actions = actions
            .child(crate::controls::button::<A>(
                "profile-email",
                "Email",
                crate::controls::Variant::Secondary,
                crate::controls::Size::Md,
                move |s: &mut UiState<A>, tx| {
                    if let Err(error) = tx.open_url(&address) {
                        s.toast.show(error.to_string());
                    }
                    s.profile.open = None;
                },
            ))
            .child(crate::controls::button::<A>(
                "profile-copy-email",
                "Copy email",
                crate::controls::Variant::Secondary,
                crate::controls::Size::Md,
                move |s: &mut UiState<A>, tx| {
                    tx.copy(copied.clone());
                    s.toast.show("Email copied");
                    s.profile.open = None;
                },
            ));
    }
    card = card.child(actions);

    match entry {
        Some(Entry::Loading) | None => {
            card = card.child(
                text("Loading...")
                    .key("profile-loading")
                    .font(ts(12.0, 400.0))
                    .color(rgb(palette.text_muted)),
            );
        }
        Some(Entry::Failed(error)) => {
            card = card.child(
                text(format!("Profile unavailable: {error}"))
                    .key("profile-failed")
                    .font(ts(12.0, 400.0))
                    .color(rgb(palette.text_muted))
                    .wrap(),
            );
        }
        Some(Entry::Ready(..)) => {}
    }
    if let Some(p) = profile {
        for contact in contacts {
            let label = match contact.kind {
                ContactKind::Email => "Email",
                ContactKind::Chat => "Chat",
                ContactKind::WorkPhone | ContactKind::MobilePhone => "Phone",
                ContactKind::Office => "Office",
            };
            card = card.child(field(label, &contact.value));
        }
        if let Some(manager) = &p.manager {
            let (id, name) = (
                manager.id.clone(),
                manager.display_name.clone().unwrap_or_default(),
            );
            let label = format!("Manager: {name}");
            card = card.child(crate::controls::button::<A>(
                "profile-manager",
                &label,
                crate::controls::Variant::Secondary,
                crate::controls::Size::Md,
                move |s: &mut UiState<A>, _| visit(s, &id, &name),
            ));
        }
        let mut reports = col().w_full().gap(4.0);
        for (index, report) in p.direct_reports.iter().enumerate() {
            let (id, name) = (
                report.id.clone(),
                report.display_name.clone().unwrap_or_default(),
            );
            let key = format!("profile-report-{index}");
            let label = name.clone();
            reports = reports.child(crate::controls::button::<A>(
                &key,
                &label,
                crate::controls::Variant::Secondary,
                crate::controls::Size::Md,
                move |s: &mut UiState<A>, _| visit(s, &id, &name),
            ));
        }
        if !p.direct_reports.is_empty() {
            card = card.child(
                col()
                    .w_full()
                    .max_h(168.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(reports),
            );
        }
        match p.direct_reports.len() {
            0 => {}
            1 => card = card.child(field("Organization", "1 direct report")),
            count => card = card.child(field("Organization", &format!("{count} direct reports"))),
        }
    }
    Some(
        el().key("profile-scrim")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(Color::BLACK.alpha(0.2))
            .center()
            .child(card),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Quiet;
    impl Actions for Quiet {
        fn open(&self, _: &str) {}
        fn send(&self, _: crate::types::SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
    }

    #[test]
    fn organization_navigation_keeps_the_way_back_and_a_new_card_resets_it() {
        let mut s = UiState::new(Quiet);
        open(&mut s, "person", "Person");
        visit(&mut s, "manager", "Manager");
        visit(&mut s, "director", "Director");
        back(&mut s);
        assert_eq!(
            s.profile.open.as_ref().map(|(id, _)| id.as_str()),
            Some("manager")
        );
        back(&mut s);
        assert_eq!(
            s.profile.open.as_ref().map(|(id, _)| id.as_str()),
            Some("person")
        );
        visit(&mut s, "manager", "Manager");
        open(&mut s, "other", "Other");
        assert!(s.profile.history.is_empty());
    }

    #[test]
    fn a_failed_refresh_keeps_the_profile_already_loaded() {
        let mut state = State::default();
        let profile = PersonProfile {
            user_id: "u".into(),
            display_name: Some("Ada".into()),
            job_title: None,
            department: None,
            company: None,
            office_location: None,
            email: None,
            user_principal_name: None,
            work_phones: vec![],
            mobile_phone: None,
            manager: None,
            direct_reports: vec![],
            time_zone: None,
            availability: None,
            status_message: None,
            out_of_office: None,
            work_location: None,
        };
        state.loaded("u".into(), Ok(profile));
        let mut s = UiState::new(Quiet);
        s.profile = state;
        open(&mut s, "u", "Ada");
        assert!(!s.profile.in_flight.contains("u"));
        if let Some(Entry::Ready(_, fetched)) = s.profile.entries.get_mut("u") {
            *fetched -= profile_model::PROFILE_MAX_AGE;
        }
        open(&mut s, "u", "Ada");
        assert!(s.profile.in_flight.contains("u"));
        let mut state = s.profile;
        state.loaded("u".into(), Err("offline".into()));
        assert!(matches!(state.entries.get("u"), Some(Entry::Ready(..))));
        state.loaded("v".into(), Err("offline".into()));
        assert!(matches!(state.entries.get("v"), Some(Entry::Failed(_))));
    }
}
