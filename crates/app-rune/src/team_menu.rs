//! Team and channel menus use the same account operations as the GPUI sidebar.

use app_backend::schemes::active_palette;
use rune::*;

use app_backend::ui_locale::tr;
use state::app_state::AppState;
use state::channel_menu::{
    ChannelMenuItem, MenuEntry, TeamMenuItem, TeamMenuState, channel_menu_entries,
    team_menu_entries,
};

use crate::types::Actions;
use crate::ui::{UiState, text, ts};
use crate::view_chatlist::{tone, update};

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
        .label(tr("sidebar.more_options"))
        .help(tr("sidebar.more_options"))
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

/// Opens the create-channel dialog for `team_id`.
pub fn open_create<A: Actions>(s: &mut UiState<A>, team_id: &str) {
    let state = &mut s.chatlist.team_menu;
    state.menu = None;
    state.create_team = Some(team_id.to_owned());
    state.name.clear();
    state.description.clear();
    state.private = false;
}

fn open_edit<A: Actions>(s: &mut UiState<A>, id: &str, delete: bool) {
    let name = crate::view_chatlist::app(s)
        .and_then(|app| app.channel_name(id))
        .unwrap_or_default();
    let state = &mut s.chatlist.team_menu;
    state.edit_channel = Some(id.to_owned());
    state.name = TextEdit::new(&name);
    state.description.clear();
    state.delete_confirm = delete;
    state.pending = false;
    state.loading = !delete;
    state.error = None;
    state.description_ready = false;
    if !delete {
        s.actions.load_channel_description(id);
    }
}

fn rule(key: &str) -> El {
    el().key(key.to_owned())
        .w_full()
        .h(1.0)
        .fill(tone(active_palette().border))
}

fn heading(label: String) -> El {
    text(label)
        .font(ts(11.0, 600.0))
        .color(tone(active_palette().text_muted))
        .padding(8.0)
}

/// The channel menu from `channel_menu_entries`, as GPUI's `channel_menu`; its two submenus
/// are drawn inline under a heading.
fn channel_menu<A: Actions + 'static>(
    s: &UiState<A>,
    app: &AppState,
    id: &str,
    mut menu: El,
) -> El {
    let menu_state = app.channel_menu_state(id);
    for (index, entry) in channel_menu_entries(menu_state).into_iter().enumerate() {
        let item = match entry {
            MenuEntry::Separator => {
                menu = menu.child(rule(&format!("channel-menu-rule-{index}")));
                continue;
            }
            MenuEntry::Item(ChannelMenuItem::Notifications) => {
                menu = notifications(s, app, id, menu);
                continue;
            }
            MenuEntry::Item(ChannelMenuItem::MoveTo) => {
                menu = menu.child(heading(ChannelMenuItem::MoveTo.label()));
                for (folder_id, name) in app.channel_move_targets(id) {
                    let (chat, key) = (id.to_owned(), format!("channel-move-{folder_id}"));
                    menu = menu.child(item(&name, &key, false, move |s: &mut UiState<A>| {
                        update(s, |state, cx| state.move_chat(&chat, Some(&folder_id), cx))
                    }));
                }
                continue;
            }
            MenuEntry::Item(item) => item,
        };
        let key = match item {
            ChannelMenuItem::Pin | ChannelMenuItem::Unpin => "channel-pin",
            ChannelMenuItem::RemoveFromSection => "channel-remove-section",
            ChannelMenuItem::Show | ChannelMenuItem::Hide => "channel-show",
            ChannelMenuItem::EditChannel => "channel-edit",
            ChannelMenuItem::ManageChannel => "channel-manage",
            ChannelMenuItem::CopyLink => "team-copy-link",
            ChannelMenuItem::DeleteChannel => "channel-delete",
            ChannelMenuItem::Notifications | ChannelMenuItem::MoveTo => continue,
        };
        let chat = id.to_owned();
        let read_only = s.read_only
            && !matches!(
                item,
                ChannelMenuItem::CopyLink | ChannelMenuItem::ManageChannel
            );
        menu = menu.child(
            self::item(
                &item.label(),
                key,
                false,
                move |s: &mut UiState<A>| match item {
                    ChannelMenuItem::EditChannel => open_edit(s, &chat, false),
                    ChannelMenuItem::DeleteChannel => open_edit(s, &chat, true),
                    _ => update(s, |state, cx| match item {
                        ChannelMenuItem::Pin => state.set_channel_pinned(&chat, true, cx),
                        ChannelMenuItem::Unpin => state.set_channel_pinned(&chat, false, cx),
                        ChannelMenuItem::RemoveFromSection => state.move_chat(&chat, None, cx),
                        ChannelMenuItem::Show => state.set_channel_shown(&chat, true, cx),
                        ChannelMenuItem::Hide => state.set_channel_shown(&chat, false, cx),
                        ChannelMenuItem::ManageChannel => {
                            state.manage_channel_in_browser(&chat, cx)
                        }
                        ChannelMenuItem::CopyLink => state.copy_channel_link(&chat, cx),
                        _ => {}
                    }),
                },
            )
            .disabled(read_only || menu_state.disables(item)),
        );
    }
    menu
}

fn notifications<A: Actions + 'static>(
    s: &UiState<A>,
    app: &AppState,
    id: &str,
    mut menu: El,
) -> El {
    use store::{ChannelNotificationLevel as Level, ChannelNotifications};
    let current = app.channel_notifications(id).unwrap_or_default();
    menu = menu.child(heading(tr("sidebar.notifications")));
    for (key, label, level) in [
        (
            "banner",
            "sidebar.notify_banner_activity",
            Level::BannerAndFeed,
        ),
        ("feed", "sidebar.notify_activity_only", Level::Feed),
        ("off", "sidebar.notify_off", Level::Off),
    ] {
        let chat = id.to_owned();
        let changed = ChannelNotifications {
            level,
            include_replies: current.include_replies && level != Level::Off,
        };
        menu = menu.child(
            item(
                &tr(label),
                &format!("channel-notify-{key}"),
                current.level == level,
                move |s: &mut UiState<A>| {
                    update(s, |state, cx| {
                        state.set_channel_notifications(&chat, changed, cx)
                    })
                },
            )
            .disabled(s.read_only),
        );
    }
    let chat = id.to_owned();
    let replies = ChannelNotifications {
        include_replies: !current.include_replies,
        ..current
    };
    menu.child(
        item(
            &tr("sidebar.include_thread_replies"),
            "channel-notify-replies",
            current.include_replies,
            move |s: &mut UiState<A>| {
                update(s, |state, cx| {
                    state.set_channel_notifications(&chat, replies, cx)
                })
            },
        )
        .disabled(s.read_only || current.level == Level::Off),
    )
}

fn team_menu<A: Actions + 'static>(
    s: &UiState<A>,
    app: &AppState,
    id: &str,
    mut menu: El,
) -> Option<El> {
    let entry = app.sidebar.teams.iter().find(|entry| entry.team.id == id)?;
    let flags = TeamMenuState {
        hidden: entry.hidden,
        can_add_channel: entry.rights.add_channel && !s.read_only,
    };
    for (index, entry) in team_menu_entries(flags).into_iter().enumerate() {
        let MenuEntry::Item(item) = entry else {
            menu = menu.child(rule(&format!("team-menu-rule-{index}")));
            continue;
        };
        let key = match item {
            TeamMenuItem::AddChannel => "team-create-channel",
            TeamMenuItem::Show | TeamMenuItem::Hide => "team-show",
            TeamMenuItem::ManageTeam => "team-manage",
            TeamMenuItem::CopyLink => "team-copy-link",
        };
        let team = id.to_owned();
        let read_only = s.read_only && matches!(item, TeamMenuItem::Show | TeamMenuItem::Hide);
        menu = menu.child(
            self::item(
                &item.label(),
                key,
                false,
                move |s: &mut UiState<A>| match item {
                    TeamMenuItem::AddChannel => open_create(s, &team),
                    _ => update(s, |state, cx| match item {
                        TeamMenuItem::Show => state.set_team_shown(&team, true, cx),
                        TeamMenuItem::Hide => state.set_team_shown(&team, false, cx),
                        TeamMenuItem::ManageTeam => state.open_manage_team(&team, cx),
                        TeamMenuItem::CopyLink => state.copy_team_link(&team, cx),
                        TeamMenuItem::AddChannel => {}
                    }),
                },
            )
            .disabled(read_only),
        );
    }
    Some(menu)
}

pub fn layer<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    if let Some(id) = &s.chatlist.team_menu.edit_channel {
        return Some(edit_dialog(s, id));
    }
    if let Some(team) = &s.chatlist.team_menu.create_team {
        return Some(create_dialog(s, team));
    }
    let (id, channel, x, y) = s.chatlist.team_menu.menu.as_ref()?;
    let app = crate::view_chatlist::app(s)?;
    let p = active_palette();
    let menu = col()
        .key("team-channel-menu")
        .w(260.0)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(tone(p.popup))
        .border(1.0, tone(p.border_strong));
    let menu = if *channel {
        channel_menu(s, app, id, menu)
    } else {
        team_menu(s, app, id, menu)?
    };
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
    struct Fake;
    impl Actions for Fake {
        fn open(&self, _: &str) {}
        fn send(&self, _: crate::types::SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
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

    fn menu_for(channel: bool) -> (Runtime<UiState<Fake>>, String) {
        let mut rt = crate::view_chatlist::tests::hosted(Fake::default());
        let team = rt.state.app.as_ref().unwrap().state.sidebar.teams[0].clone();
        let id = if channel {
            team.channels[0].id.clone()
        } else {
            team.team.id.clone()
        };
        rt.update(|s, _| {
            s.screens.screen = crate::screens::Screen::Teams;
            open(s, &id, channel, 200.0, 100.0);
        });
        crate::view_chatlist::tests::frame(&mut rt);
        (rt, id)
    }

    fn menu_labels(rt: &Runtime<UiState<Fake>>) -> Vec<String> {
        rt.elements()
            .into_iter()
            .filter(|e| e.role == "menuitem")
            .filter_map(|e| e.label)
            .collect()
    }

    #[test]
    fn channel_menu_follows_the_shared_entries() {
        let _guard = app_backend::ui_locale::locale_test_lock();
        app_backend::ui_locale::apply_locale("en");
        let (rt, id) = menu_for(true);
        let app = &rt.state.app.as_ref().unwrap().state;
        let expected: Vec<String> = channel_menu_entries(app.channel_menu_state(&id))
            .into_iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item(ChannelMenuItem::Notifications | ChannelMenuItem::MoveTo) => None,
                MenuEntry::Item(item) => Some(item.label()),
                MenuEntry::Separator => None,
            })
            .collect();
        let labels = menu_labels(&rt);
        for label in &expected {
            assert!(labels.contains(label), "{label} missing from {labels:?}");
        }
        assert!(labels.contains(&tr("sidebar.notify_banner_activity")));
        assert!(labels.contains(&tr("sidebar.include_thread_replies")));
    }

    #[test]
    fn notification_rows_mark_the_current_level() {
        let (rt, id) = menu_for(true);
        let level = rt
            .state
            .app
            .as_ref()
            .unwrap()
            .state
            .channel_notifications(&id)
            .unwrap_or_default()
            .level;
        let key = match level {
            store::ChannelNotificationLevel::BannerAndFeed => "channel-notify-banner",
            store::ChannelNotificationLevel::Feed => "channel-notify-feed",
            store::ChannelNotificationLevel::Off => "channel-notify-off",
        };
        let elements = rt.elements();
        let row = elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no element {key}"));
        assert_eq!(row.role, "menuitem");
        assert!(
            row.focusable && row.item_selected,
            "{key} should be selected"
        );
        assert_eq!(row.fill.a, 0.0, "{key} is filled at rest");
    }

    #[test]
    fn channel_menu_pins_the_channel_in_the_shared_state() {
        let (mut rt, id) = menu_for(true);
        crate::view_chatlist::tests::click(&mut rt, "channel-pin");
        let pinned = rt.state.app.as_ref().unwrap().state.channel_pinned(&id);
        assert!(pinned);
        assert!(rt.state.chatlist.team_menu.menu.is_none());
    }

    #[test]
    fn team_menu_follows_the_shared_entries() {
        let _guard = app_backend::ui_locale::locale_test_lock();
        app_backend::ui_locale::apply_locale("en");
        let (rt, _) = menu_for(false);
        let labels = menu_labels(&rt);
        assert!(labels.contains(&TeamMenuItem::ManageTeam.label()));
        assert!(labels.contains(&TeamMenuItem::CopyLink.label()));
        assert!(labels.contains(&TeamMenuItem::Hide.label()));
    }
}
