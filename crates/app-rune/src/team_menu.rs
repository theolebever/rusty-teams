//! Team and channel menus use the same account operations as the GPUI sidebar.

use app_backend::schemes::active_palette;
use rune::*;

use crate::types::Actions;
use crate::ui::{UiState, text, ts};
use crate::view_chatlist::tone;

#[derive(Default)]
pub struct State {
    menu: Option<(String, bool, f32, f32)>,
    anchor: (f32, f32),
    create_team: Option<String>,
    name: TextEdit,
    description: TextEdit,
    private: bool,
    edit_channel: Option<String>,
    delete_confirm: bool,
    pending: bool,
    loading: bool,
    description_ready: bool,
    error: Option<String>,
}

pub fn open<A: Actions>(s: &mut UiState<A>, id: &str, channel: bool, x: f32, y: f32) {
    s.chatlist.team_menu.menu = Some((id.into(), channel, x, y));
}

pub fn more<A: Actions + 'static>(id: &str, channel: bool) -> El {
    let id = id.to_owned();
    row()
        .key(format!("team-more-{channel}-{id}"))
        .size(24.0, 24.0)
        .center()
        .radius(6.0)
        .label("More options")
        .help("More options")
        .hover(tone(active_palette().row_hover))
        .on_pointer_move(|s: &mut UiState<A>, at| s.chatlist.team_menu.anchor = (at.x, at.y))
        .on_press(move |s: &mut UiState<A>| {
            let (x, y) = s.chatlist.team_menu.anchor;
            open(s, &id, channel, x, y);
        })
        .child(crate::icons::sym("more_horiz", 14.0).color(tone(active_palette().text_soft)))
}

fn item<A: Actions + 'static>(
    label: &str,
    key: &str,
    selected: bool,
    action: impl Fn(&mut UiState<A>) + 'static,
) -> El {
    crate::controls::menu_item::<A>(
        key,
        label,
        selected.then_some("check"),
        selected,
        move |s: &mut UiState<A>| {
            s.chatlist.team_menu.menu = None;
            action(s);
        },
    )
}

pub fn layer<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    if let Some(id) = &s.chatlist.team_menu.edit_channel {
        return Some(edit_dialog(s, id));
    }
    if let Some(team) = &s.chatlist.team_menu.create_team {
        return Some(create_dialog(s, team));
    }
    let (id, channel, x, y) = s.chatlist.team_menu.menu.as_ref()?;
    let p = active_palette();
    let mut menu = col()
        .key("team-channel-menu")
        .w(260.0)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(tone(p.popup))
        .border(1.0, tone(p.border_strong));
    let copy_id = id.clone();
    let is_channel = *channel;
    menu = menu.child(item(
        "Copy link",
        "team-copy-link",
        false,
        move |s: &mut UiState<A>| s.actions.copy_team_link(&copy_id, is_channel),
    ));
    if !s.read_only {
        if *channel {
            let row = s.channel(id)?;
            if let Some(team) = s
                .teams
                .iter()
                .find(|team| team.channels.iter().any(|channel| channel.id == *id))
            {
                let rights = s
                    .chatlist
                    .team_details
                    .get(&team.id)
                    .map(|details| details.rights)
                    .unwrap_or_default();
                for (delete, allowed, label) in [
                    (false, rights.owner || rights.edit_channel, "Edit channel"),
                    (
                        true,
                        rights.owner || rights.delete_channel,
                        "Delete channel",
                    ),
                ] {
                    if allowed {
                        let (id, name) = (id.clone(), row.name.clone());
                        menu = menu.child(item(
                            label,
                            if delete {
                                "channel-delete"
                            } else {
                                "channel-edit"
                            },
                            false,
                            move |s: &mut UiState<A>| {
                                let state = &mut s.chatlist.team_menu;
                                state.edit_channel = Some(id.clone());
                                state.name = TextEdit::new(&name);
                                state.description.clear();
                                state.delete_confirm = delete;
                                state.pending = false;
                                state.loading = !delete;
                                state.error = None;
                                state.description_ready = false;
                                if !delete {
                                    s.actions.load_channel_description(&id);
                                }
                            },
                        ));
                    }
                }
            }
            let pinned = s.chatlist.pinned_channels.contains(id);
            let chat = id.clone();
            menu = menu.child(item(
                if pinned {
                    "Unpin channel"
                } else {
                    "Pin channel"
                },
                "channel-pin",
                false,
                move |s: &mut UiState<A>| s.actions.set_channel_pinned(&chat, !pinned),
            ));
            let (chat, shown) = (id.clone(), row.hidden);
            menu = menu.child(item(
                if shown { "Show" } else { "Hide" },
                "channel-show",
                false,
                move |s: &mut UiState<A>| s.actions.set_channel_shown(&chat, shown),
            ));
            let chat = id.clone();
            menu = menu.child(item(
                "Mark all as read",
                "channel-read",
                false,
                move |s: &mut UiState<A>| s.actions.set_chat_read(&chat, true),
            ));
            let current = s
                .chatlist
                .channel_details
                .get(id)
                .map(|details| details.notifications)
                .unwrap_or_default();
            menu = menu.child(
                text("Channel notifications")
                    .font(ts(11.0, 600.0))
                    .color(tone(p.text_muted))
                    .padding(8.0),
            );
            for (key, label, level) in [
                (
                    "banner",
                    "Banner and feed",
                    store::ChannelNotificationLevel::BannerAndFeed,
                ),
                (
                    "feed",
                    "Only show in feed",
                    store::ChannelNotificationLevel::Feed,
                ),
                ("off", "Off", store::ChannelNotificationLevel::Off),
            ] {
                let chat = id.clone();
                menu = menu.child(item(
                    label,
                    &format!("channel-notify-{key}"),
                    current.level == level,
                    move |s: &mut UiState<A>| {
                        s.actions.set_channel_notifications(
                            &chat,
                            store::ChannelNotifications { level, ..current },
                        )
                    },
                ));
            }
            let chat = id.clone();
            menu = menu.child(item(
                "Include replies",
                "channel-notify-replies",
                current.include_replies,
                move |s: &mut UiState<A>| {
                    s.actions.set_channel_notifications(
                        &chat,
                        store::ChannelNotifications {
                            include_replies: !current.include_replies,
                            ..current
                        },
                    );
                },
            ));
        } else {
            let team = s.teams.iter().find(|team| &team.id == id)?;
            let shown = s
                .chatlist
                .team_details
                .get(id)
                .is_some_and(|details| details.hidden);
            let team_id = id.clone();
            menu = menu.child(item(
                if shown { "Show" } else { "Hide" },
                "team-show",
                false,
                move |s: &mut UiState<A>| s.actions.set_team_shown(&team_id, shown),
            ));
            let channels: Vec<_> = team
                .channels
                .iter()
                .map(|channel| channel.id.clone())
                .collect();
            menu = menu.child(item(
                "Mark all as read",
                "team-read",
                false,
                move |s: &mut UiState<A>| {
                    for channel in &channels {
                        s.actions.set_chat_read(channel, true);
                    }
                },
            ));
            if s.chatlist
                .team_details
                .get(id)
                .is_some_and(|details| details.rights.owner || details.rights.add_channel)
            {
                let team_id = id.clone();
                menu = menu.child(item(
                    "Add channel",
                    "team-create-channel",
                    false,
                    move |s: &mut UiState<A>| {
                        s.chatlist.team_menu.create_team = Some(team_id.clone());
                        s.chatlist.team_menu.name.clear();
                        s.chatlist.team_menu.description.clear();
                        s.chatlist.team_menu.private = false;
                    },
                ));
            }
        }
    }
    Some(
        el().key("team-menu-layer")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .child(
                el().key("team-menu-backdrop")
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .on_press(|s: &mut UiState<A>| s.chatlist.team_menu.menu = None),
            )
            .child(menu.pin(Some(*x), Some(y.min(350.0)), None, None)),
    )
}

pub fn description<A: Actions>(s: &mut UiState<A>, id: &str, result: Result<String, String>) {
    let state = &mut s.chatlist.team_menu;
    if state.edit_channel.as_deref() != Some(id) || state.delete_confirm {
        return;
    }
    state.loading = false;
    match result {
        Ok(value) => {
            state.description = TextEdit::new(value);
            state.description_ready = true;
            state.error = None;
        }
        Err(error) => state.error = Some(error),
    }
}

pub fn changed<A: Actions>(
    s: &mut UiState<A>,
    id: &str,
    deleted: bool,
    result: Result<(), String>,
) {
    let state = &mut s.chatlist.team_menu;
    if state.edit_channel.as_deref() != Some(id) || !state.pending {
        return;
    }
    state.pending = false;
    match result {
        Err(error) => state.error = Some(error),
        Ok(()) => {
            state.edit_channel = None;
            if deleted && s.selected.as_deref() == Some(id) {
                s.selected = None;
                s.messages.clear();
            }
            s.toast.show(if deleted {
                "Channel deleted"
            } else {
                "Channel updated"
            });
        }
    }
}

fn edit_dialog<A: Actions + 'static>(s: &UiState<A>, id: &str) -> El {
    let state = &s.chatlist.team_menu;
    let mut body = col().w_full().gap(12.0).padding(16.0).child(
        text(if state.delete_confirm {
            "Delete this channel? Its conversations and files may become unavailable."
        } else {
            "Edit channel"
        })
        .font(ts(16.0, 600.0))
        .wrap(),
    );
    if !state.delete_confirm {
        body = body.child(
            text_input(&state.name, ts(14.0, 400.0))
                .key("channel-edit-name")
                .label("Channel name")
                .w_full()
                .on_edit(|s: &mut UiState<A>| &mut s.chatlist.team_menu.name),
        );
        if state.description_ready {
            body = body.child(
                text_input(&state.description, ts(14.0, 400.0))
                    .key("channel-edit-description")
                    .label("Description")
                    .w_full()
                    .on_edit(|s: &mut UiState<A>| &mut s.chatlist.team_menu.description),
            );
        }
    }
    if let Some(error) = &state.error {
        body = body.child(text(error.clone()).font(ts(12.0, 400.0)).wrap());
    }
    let id = id.to_owned();
    body = body.child(crate::screens::button(
        if state.pending {
            "Saving…"
        } else if state.delete_confirm {
            "Confirm deletion"
        } else {
            "Save"
        },
        "channel-edit-submit",
        move |s: &mut UiState<A>, _| {
            let state = &mut s.chatlist.team_menu;
            if s.read_only || state.pending || state.loading {
                return;
            }
            if !state.delete_confirm
                && (state.name.text.trim().is_empty()
                    || state.name.text.trim().chars().count() > teams_core::MAX_CHANNEL_NAME_LENGTH
                    || state.description.text.chars().count()
                        > teams_core::MAX_CHANNEL_DESCRIPTION_LENGTH)
            {
                state.error = Some(
                    "Enter a name of 1–50 characters and a description of at most 1024 characters."
                        .into(),
                );
                return;
            }
            // A failed description fetch must not erase the server's description.
            if !state.delete_confirm && !state.description_ready {
                s.actions.load_channel_description(&id);
                state.loading = true;
                state.error = None;
                return;
            }
            state.pending = true;
            s.actions.change_channel(
                &id,
                (!state.delete_confirm)
                    .then(|| (state.name.text.clone(), state.description.text.clone())),
            );
        },
    ));
    crate::shortcuts::card("channel-edit-dialog", 420.0, body, |s: &mut UiState<A>| {
        if !s.chatlist.team_menu.pending {
            s.chatlist.team_menu.edit_channel = None;
        }
    })
}

fn create_dialog<A: Actions + 'static>(s: &UiState<A>, team: &str) -> El {
    let p = active_palette();
    let state = &s.chatlist.team_menu;
    let target = team.to_owned();
    let mut dialog = col()
        .key("create-channel-dialog")
        .w(420.0)
        .padding(20.0)
        .gap(12.0)
        .radius(8.0)
        .role("dialog")
        .label("Create channel")
        .fill(tone(p.popup))
        .modal(true, |s: &mut UiState<A>| {
            s.chatlist.team_menu.create_team = None
        })
        .child(
            text("Create channel")
                .font(ts(18.0, 600.0))
                .color(tone(p.foreground)),
        )
        .child(
            text_input(&state.name, ts(14.0, 400.0))
                .key("channel-name")
                .w_full()
                .label("Channel name")
                .placeholder("Channel name", tone(p.text_muted))
                .color(tone(p.foreground))
                .on_edit(|s: &mut UiState<A>| &mut s.chatlist.team_menu.name),
        )
        .child(
            text_input(&state.description, ts(14.0, 400.0))
                .key("channel-description")
                .w_full()
                .label("Description")
                .placeholder("Description", tone(p.text_muted))
                .color(tone(p.foreground))
                .on_edit(|s: &mut UiState<A>| &mut s.chatlist.team_menu.description),
        );
    if s.chatlist
        .team_details
        .get(team)
        .is_some_and(|details| details.rights.owner || details.rights.add_private_channel)
    {
        dialog = dialog.child(item(
            "Private channel",
            "channel-private",
            state.private,
            |s: &mut UiState<A>| s.chatlist.team_menu.private = !s.chatlist.team_menu.private,
        ));
    }
    dialog = dialog.child(row().gap(8.0).justify_end()
        .child(crate::screens::button("Cancel", "channel-create-cancel", |s: &mut UiState<A>, _| s.chatlist.team_menu.create_team = None))
        .child(crate::screens::button("Create", "channel-create-confirm", move |s: &mut UiState<A>, _| {
            let draft = &s.chatlist.team_menu;
            if draft.name.text.trim().is_empty() || draft.name.text.trim().chars().count() > teams_core::MAX_CHANNEL_NAME_LENGTH
                || draft.description.text.chars().count() > teams_core::MAX_CHANNEL_DESCRIPTION_LENGTH {
                s.toast.show("Enter a channel name of 1–50 characters and a description of at most 1024 characters.");
                return;
            }
            s.actions.create_channel(&target, &draft.name.text, &draft.description.text, draft.private);
            s.chatlist.team_menu.create_team = None;
        })));
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(Color::BLACK.alpha(0.2))
        .child(dialog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake(std::cell::RefCell<Vec<String>>);
    impl Actions for Fake {
        fn open(&self, _: &str) {}
        fn send(&self, _: crate::types::SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
        fn set_channel_pinned(&self, id: &str, pinned: bool) {
            self.0.borrow_mut().push(format!("pin {id} {pinned}"));
        }
    }

    #[test]
    fn channel_edit_keeps_inputs_on_failure_and_ignores_stale_descriptions() {
        let mut s = UiState::new(Fake::default());
        s.chatlist.team_menu.edit_channel = Some("channel".into());
        s.chatlist.team_menu.loading = true;
        description(&mut s, "other", Ok("wrong".into()));
        assert!(s.chatlist.team_menu.loading);
        description(&mut s, "channel", Err("offline".into()));
        assert!(!s.chatlist.team_menu.description_ready);
        description(&mut s, "channel", Ok("Existing description".into()));
        assert!(s.chatlist.team_menu.description_ready);
        s.chatlist.team_menu.name = TextEdit::new("New name");
        s.chatlist.team_menu.pending = true;
        changed(&mut s, "channel", false, Err("denied".into()));
        assert_eq!(s.chatlist.team_menu.name.text, "New name");
        assert_eq!(
            s.chatlist.team_menu.description.text,
            "Existing description"
        );
        assert_eq!(
            s.chatlist.team_menu.edit_channel.as_deref(),
            Some("channel")
        );
        assert!(!s.chatlist.team_menu.pending);
    }

    #[test]
    fn notification_rows_use_selected_state_instead_of_a_text_check() {
        use crate::types::ChannelDetails;

        let mut s = UiState::new(Fake::default());
        s.screens.screen = crate::screens::Screen::Teams;
        s.teams.push(crate::types::TeamRow {
            id: "team".into(),
            name: "Team".into(),
            channels: vec![crate::types::ChannelRow {
                id: "channel".into(),
                name: "General".into(),
                hidden: false,
                unread: false,
            }],
        });
        s.chatlist.channel_details.insert(
            "channel".into(),
            ChannelDetails {
                notifications: store::ChannelNotifications {
                    level: store::ChannelNotificationLevel::BannerAndFeed,
                    include_replies: true,
                },
                ..Default::default()
            },
        );
        open(&mut s, "channel", true, 200.0, 100.0);
        let mut rt = Runtime::new(
            s,
            crate::ui::view::<Fake>,
            (1280.0, 800.0),
            Env {
                system_dark: false,
                scale: 1.0,
            },
        );
        rt.frame(1.0);
        let elements = rt.elements();
        let row = |key: &str| {
            elements
                .iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("no element {key}"))
        };
        for (key, label) in [
            ("channel-notify-banner", "Banner and feed"),
            ("channel-notify-replies", "Include replies"),
        ] {
            let e = row(key);
            assert_eq!(e.role, "menuitem", "{key}");
            assert_eq!(e.label.as_deref(), Some(label), "{key}");
            assert!(
                e.focusable && e.item_selected,
                "{key} should be a selected menu row"
            );
            assert_eq!(e.fill.a, 0.0, "{key} is filled at rest");
        }
        assert!(
            elements
                .iter()
                .all(|e| e.text.as_deref().is_none_or(|text| !text.contains('✓'))),
            "no textual checkmarks in the menu"
        );
    }

    #[test]
    fn channel_menu_pins_the_channel() {
        let mut s = UiState::new(Fake::default());
        s.screens.screen = crate::screens::Screen::Teams;
        s.teams.push(crate::types::TeamRow {
            id: "team".into(),
            name: "Team".into(),
            channels: vec![crate::types::ChannelRow {
                id: "channel".into(),
                name: "General".into(),
                hidden: false,
                unread: false,
            }],
        });
        open(&mut s, "channel", true, 200.0, 100.0);
        let mut rt = Runtime::new(
            s,
            crate::ui::view::<Fake>,
            (1280.0, 800.0),
            Env {
                system_dark: false,
                scale: 1.0,
            },
        );
        rt.frame(1.0);
        let (x, y) = rt.find("channel-pin").expect("pin menu item");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(*rt.state.actions.0.borrow(), ["pin channel true"]);
        assert!(rt.state.chatlist.team_menu.menu.is_none());
    }
}
