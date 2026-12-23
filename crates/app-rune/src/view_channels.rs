//! The Teams list: its header and filter, pinned channels, then each team with its channels.
//! Rows, badges and order come from the shared sidebar model, as GPUI's `channels_body` and
//! `sidebar/channel_filter_bar.rs` draw them.

use std::collections::HashSet;

use app_backend::schemes::active_palette;
use app_backend::ui_locale::tr;
use rune::*;
use state::app_state::AppState;
use state::channel_filter::{ChannelFilter, channel_filter_placeholder, channel_unread_pill};
use state::chat_filter::{filter_close_box, filter_show_box};
use state::sidebar_model::{
    ChannelOrderInput, MentionBadge, NameStyle, channel_badge, channel_name_style, channel_shown,
    channel_shows_unread, channel_time, is_private_channel, team_badge, team_channel_rows,
    team_hoisted, team_name_style, visible_channel_ids,
};
use store::{ChannelNotificationLevel, ChannelRecord, SidebarTeam};

use crate::icons::sym;
use crate::types::Actions;
use crate::ui::{UiState, open_chat, text, ts};
use crate::view_chatlist::{
    Pill, TEAMS, app, chip, count_pill, name_font, section_header, tone, update,
};

const HEADER_H: f32 = 52.0;
const ICON_BUTTON: f32 = 32.0;
const TEAM_ROW_H: f32 = 36.0;
const CHANNEL_ROW_H: f32 = 32.0;
const PINNED_ROW_H: f32 = 48.0;
const SECTION_H: f32 = 30.0;
const CHANNEL_INDENT: f32 = 56.0;
const TEAM_ICON: f32 = 20.0;

/// What the Teams list keeps between frames; the rest lives in the shared state.
#[derive(Default)]
pub struct State {
    /// Teams whose hidden channels show under "See all channels".
    pub revealed: HashSet<String>,
    pub hidden_teams_open: bool,
    pub filter_open: bool,
    pub filter: TextEdit,
    pub unread_only: bool,
    more: bool,
    new_items: bool,
}

/// The combined view filters channels with the chat filter; the Teams screen has its own.
fn channel_filter<A: Actions>(s: &UiState<A>) -> ChannelFilter {
    if crate::view_chatlist::combined(s) {
        ChannelFilter {
            text: s.chatlist.filter.text.clone(),
            unread_only: s.chatlist.filters.contains(&Pill::Unread),
        }
    } else {
        ChannelFilter {
            text: s.chatlist.channels.filter.text.clone(),
            unread_only: s.chatlist.channels.unread_only,
        }
    }
}

/// The channel ids in the order the Teams list shows them, for Alt+Up and Alt+Down.
pub(crate) fn visible_ids<A: Actions>(s: &UiState<A>) -> Vec<String> {
    let Some(app) = app(s) else {
        return Vec::new();
    };
    let filter = channel_filter(s);
    let teams = if filter.is_active() {
        filter.apply(&app.sidebar.teams)
    } else {
        app.sidebar.teams.clone()
    };
    let no_collapsed = HashSet::new();
    let input = ChannelOrderInput {
        teams: &teams,
        pinned_ids: if filter.is_active() {
            &[]
        } else {
            &app.directory.pinned_channels
        },
        collapsed_teams: if filter.is_active() {
            &no_collapsed
        } else {
            &app.collapsed_teams
        },
        revealed_channel_teams: &s.chatlist.channels.revealed,
        hidden_teams_open: s.chatlist.channels.hidden_teams_open,
        selected_channel: s.selected.as_deref(),
    };
    visible_channel_ids(&input)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

fn icon_button<A: Actions + 'static>(
    key: &str,
    glyph: &str,
    label: String,
    active: bool,
    action: impl Fn(&mut UiState<A>, &mut Tx) + 'static,
) -> El {
    let p = active_palette();
    row()
        .key(key.to_owned())
        .size(ICON_BUTTON, ICON_BUTTON)
        .center()
        .radius(8.0)
        .fill(if active {
            tone(p.popup_hover)
        } else {
            Color::TRANSPARENT
        })
        .hover(tone(p.popup_hover))
        .label(label.clone())
        .help(label)
        .on_press_tx(action)
        .child(sym(glyph, 16.0).color(tone(if active { p.accent_text } else { p.text_soft })))
}

/// The Teams screen: header, filter bar and the list.
pub fn screen<A: Actions + 'static>(s: &UiState<A>) -> El {
    let p = active_palette();
    let state = &s.chatlist.channels;
    let filter_label = if state.filter_open {
        filter_close_box()
    } else {
        filter_show_box()
    };
    let header = row()
        .key("teams-header")
        .w_full()
        .h(HEADER_H)
        .pl(16.0)
        .pr(12.0)
        .gap(6.0)
        .center_y()
        .child(
            text(tr("rail.teams"))
                .font(ts(16.0, 700.0))
                .color(tone(p.foreground))
                .grow(1.0)
                .min_w(0.0),
        )
        .child(icon_button(
            "teams-more",
            "more_horiz",
            tr("sidebar.more_options"),
            state.more,
            |s: &mut UiState<A>, _| s.chatlist.channels.more = !s.chatlist.channels.more,
        ))
        .child(icon_button(
            "teams-filter",
            "search",
            filter_label,
            state.filter_open,
            |s: &mut UiState<A>, tx| {
                let state = &mut s.chatlist.channels;
                state.filter_open = !state.filter_open;
                if state.filter_open {
                    tx.focus("channel-filter-input", false);
                } else {
                    state.filter.clear();
                }
            },
        ))
        .child(icon_button(
            "teams-new",
            "edit",
            tr("sidebar.new_items"),
            state.new_items,
            |s: &mut UiState<A>, _| s.chatlist.channels.new_items = !s.chatlist.channels.new_items,
        ));
    let mut bar = col().w_full().pb(8.0).gap(8.0);
    if state.filter_open {
        bar = bar.child(
            row()
                .mx(16.0)
                .h(32.0)
                .pl(10.0)
                .pr(4.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(tone(p.surface_raised))
                .child(sym("search", 14.0).color(tone(p.text_muted)))
                .child(
                    text_input(&state.filter, ts(13.0, 400.0))
                        .key("channel-filter-input")
                        .label(channel_filter_placeholder())
                        .placeholder(channel_filter_placeholder(), tone(p.text_muted))
                        .color(tone(p.foreground))
                        .grow(1.0)
                        .min_w(0.0)
                        .on_edit(|s: &mut UiState<A>| &mut s.chatlist.channels.filter),
                ),
        );
    }
    bar = bar.child(
        row().px(16.0).child(
            chip(
                "channel-filter-unread",
                &channel_unread_pill(),
                state.unread_only,
            )
            .on_press(|s: &mut UiState<A>| {
                s.chatlist.channels.unread_only = !s.chatlist.channels.unread_only
            }),
        ),
    );
    col()
        .key("teams")
        .w(320.0)
        .h_full()
        .min_h(0.0)
        .fill(tone(p.surface))
        .child(header)
        .child(bar)
        .child(
            col()
                .key("teams-scroll")
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(teams(s)),
        )
}

/// The header's "..." and new-items menus.
pub fn menus<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    let state = &s.chatlist.channels;
    if !state.more && !state.new_items {
        return None;
    }
    let p = active_palette();
    let (anchor, key) = if state.more {
        ("teams-more", "teams-more-menu")
    } else {
        ("teams-new", "teams-new-menu")
    };
    let mut menu = col()
        .key(key)
        .w(220.0)
        .padding(6.0)
        .gap(4.0)
        .radius(8.0)
        .fill(tone(p.popup))
        .border(1.0, tone(p.border))
        .anchored(anchor, Side::Bottom, Align::End, 4.0)
        .modal(true, |s: &mut UiState<A>| {
            s.chatlist.channels.more = false;
            s.chatlist.channels.new_items = false;
        });
    let close = |s: &mut UiState<A>| {
        s.chatlist.channels.more = false;
        s.chatlist.channels.new_items = false;
    };
    if state.more {
        menu = menu
            .child(
                crate::controls::menu_item::<A>(
                    "teams-read-all",
                    &tr("sidebar.mark_all_read"),
                    None,
                    false,
                    move |s| {
                        close(s);
                        update(s, |state, cx| state.mark_all_channels_read(cx));
                    },
                )
                .disabled(s.read_only),
            )
            .child(crate::controls::menu_item::<A>(
                "teams-collapse-all",
                &tr("sidebar.collapse_all"),
                None,
                false,
                move |s| {
                    close(s);
                    update(s, |state, cx| {
                        let ids: Vec<String> = state
                            .sidebar
                            .teams
                            .iter()
                            .map(|entry| entry.team.id.clone())
                            .collect();
                        state.collapse_teams(ids, cx);
                    });
                },
            ));
        return Some(menu);
    }
    let channel_selected = s
        .selected
        .as_deref()
        .is_some_and(|id| team_of(app(s), id).is_some());
    let team_id = s
        .selected
        .as_deref()
        .and_then(|id| team_of(app(s), id))
        .filter(|entry| entry.rights.add_channel && !s.read_only)
        .map(|entry| entry.team.id.clone());
    let no_team = team_id.is_none();
    menu = menu
        .child(
            crate::controls::menu_item::<A>(
                "teams-new-post",
                &tr("sidebar.new_message"),
                None,
                false,
                move |s| close(s),
            )
            .on_press_tx(move |s: &mut UiState<A>, tx: &mut Tx| {
                close(s);
                tx.focus("composer", false);
            })
            .disabled(!channel_selected),
        )
        .child(
            crate::controls::menu_item::<A>(
                "teams-new-channel",
                &tr("sidebar.new_channel"),
                None,
                false,
                move |s| {
                    close(s);
                    if let Some(team_id) = &team_id {
                        crate::team_menu::open_create(s, team_id);
                    }
                },
            )
            .disabled(no_team),
        );
    Some(menu)
}

fn team_of<'a>(app: Option<&'a AppState>, channel_id: &str) -> Option<&'a SidebarTeam> {
    app?.sidebar.teams.iter().find(|entry| {
        entry
            .channels
            .iter()
            .any(|channel| channel.id == channel_id)
    })
}

fn plain_header(label: String, live: bool) -> El {
    row()
        .w_full()
        .h(SECTION_H)
        .mt(4.0)
        .px(10.0)
        .center_y()
        .child(
            text(label)
                .font(ts(12.0, 600.0))
                .color(tone(active_palette().text_soft))
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(live.then(live_camera))
}

fn live_camera() -> El {
    sym("meeting_live", 15.0).color(tone(active_palette().accent_text))
}

fn mention_badge(badge: MentionBadge) -> El {
    let accent = tone(active_palette().accent_text);
    match badge {
        MentionBadge::Count(count) => count_pill(count, false),
        MentionBadge::Channel => sym("tag", 14.0).color(accent),
        MentionBadge::Team => sym("group", 14.0).color(accent),
    }
}

fn notification_badge(level: ChannelNotificationLevel) -> Option<El> {
    let glyph = match level {
        ChannelNotificationLevel::BannerAndFeed => "notifications",
        ChannelNotificationLevel::Off => "notifications_off",
        ChannelNotificationLevel::Feed => return None,
    };
    Some(sym(glyph, 14.0).color(tone(active_palette().text_muted)))
}

fn chevron(open: bool, size: f32) -> El {
    sym(
        if open {
            "keyboard_arrow_down"
        } else {
            "keyboard_arrow_right"
        },
        size,
    )
    .color(tone(active_palette().text_muted))
}

/// The pinned channels, then every team, as GPUI's `channels_body`.
pub(crate) fn teams<A: Actions + 'static>(s: &UiState<A>) -> El {
    let Some(app) = app(s) else {
        return el();
    };
    let filter = channel_filter(s);
    let filtering = filter.is_active();
    if app.sidebar.teams.is_empty() {
        return el();
    }
    let teams = if filtering {
        filter.apply(&app.sidebar.teams)
    } else {
        app.sidebar.teams.clone()
    };
    let mut list = col().key("team-list").w_full().px(6.0);
    let live_any = teams
        .iter()
        .flat_map(|entry| &entry.channels)
        .any(|channel| app.running_meeting(&channel.id).is_some());
    if crate::view_chatlist::combined(s) {
        list = list.child(section_header(
            s,
            TEAMS,
            &tr("settings.notifications.teams_channels"),
            0,
        ));
        if app.collapsed.contains(TEAMS) {
            return list;
        }
    }
    if !filtering {
        let pinned: Vec<(&SidebarTeam, &ChannelRecord)> = app
            .directory
            .pinned_channels
            .iter()
            .filter_map(|id| {
                teams.iter().find_map(|entry| {
                    entry
                        .channels
                        .iter()
                        .find(|channel| &channel.id == id)
                        .map(|channel| (entry, channel))
                })
            })
            .collect();
        if !pinned.is_empty() {
            list = list.child(plain_header(tr("sidebar.pinned"), false));
            for (entry, channel) in pinned {
                list = list.child(
                    channel_card(s, app, entry, channel, false)
                        .key(format!("pinned-channel-{}", channel.id)),
                );
            }
        }
    }
    if !crate::view_chatlist::combined(s) {
        list = list.child(plain_header(
            tr("settings.notifications.teams_channels"),
            live_any,
        ));
    }
    let hidden: Vec<&SidebarTeam> = teams.iter().filter(|entry| entry.hidden).collect();
    for entry in teams
        .iter()
        .filter(|entry| !entry.hidden || team_hoisted(entry))
    {
        list = team_block(s, app, list, entry, entry.hidden, filtering);
    }
    if !hidden.is_empty() {
        let holds_selection = hidden.iter().any(|entry| {
            entry
                .channels
                .iter()
                .any(|channel| s.selected.as_deref() == Some(channel.id.as_str()))
        });
        let open = s.chatlist.channels.hidden_teams_open || holds_selection;
        list = list.child(
            row()
                .key("hidden-teams")
                .w_full()
                .h(CHANNEL_ROW_H)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .hover(tone(active_palette().row_hover))
                .on_press(|s: &mut UiState<A>| {
                    s.chatlist.channels.hidden_teams_open = !s.chatlist.channels.hidden_teams_open
                })
                .child(chevron(open, 12.0))
                .child(
                    text(format!("{} ({})", tr("sidebar.hidden_teams"), hidden.len()))
                        .font(ts(12.5, 400.0))
                        .color(tone(active_palette().text_muted)),
                ),
        );
        if open {
            for entry in hidden {
                list = team_block(s, app, list, entry, false, filtering);
            }
        }
    }
    list
}

fn team_block<A: Actions + 'static>(
    s: &UiState<A>,
    app: &AppState,
    mut list: El,
    entry: &SidebarTeam,
    hoisted_only: bool,
    filtering: bool,
) -> El {
    let p = active_palette();
    let team_id = entry.team.id.clone();
    let expanded = filtering || app.team_expanded(&team_id);
    let (font, color) = name_font(team_name_style(entry, expanded), 13.5);
    let live = !expanded
        && entry
            .channels
            .iter()
            .any(|channel| app.running_meeting(&channel.id).is_some());
    let (toggle, menu) = (team_id.clone(), team_id.clone());
    list = list.child(
        row()
            .key(format!("team-{team_id}"))
            .w_full()
            .h(TEAM_ROW_H)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .hover(tone(p.row_hover))
            .label(entry.team.name.clone())
            .on_press(move |s: &mut UiState<A>| {
                update(s, |state, cx| state.toggle_team_collapsed(&toggle, cx))
            })
            .on_secondary_press(move |s: &mut UiState<A>, at, _| {
                crate::team_menu::open(s, &menu, false, at.x, at.y)
            })
            .child(chevron(expanded, 14.0))
            .child(crate::avatar::team(
                s,
                &entry.team.name,
                &team_id,
                TEAM_ICON,
            ))
            .child(
                text(entry.team.name.clone())
                    .font(font)
                    .color(color)
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .children(team_badge(entry, expanded).map(mention_badge))
            .children(live.then(live_camera))
            .child(crate::team_menu::more::<A>(&team_id, false)),
    );
    if !expanded {
        return list;
    }
    let selected = s.selected.as_deref();
    let is_selected = |channel: &ChannelRecord| selected == Some(channel.id.as_str());
    let revealed = s.chatlist.channels.revealed.contains(&team_id);
    let rows = team_channel_rows(entry, hoisted_only, revealed, is_selected);
    for channel in &rows.shown {
        let style = channel_name_style(
            channel_shows_unread(entry, channel),
            channel_shown(entry, &channel.id),
            is_selected(channel),
        );
        list = list.child(channel_row::<A>(
            app,
            entry,
            channel,
            style,
            is_selected(channel),
        ));
    }
    if rows.hidden_count == 0 {
        return list;
    }
    for channel in rows.revealed {
        let style = channel_name_style(channel_shows_unread(entry, channel), false, false);
        list = list.child(channel_row::<A>(app, entry, channel, style, false));
    }
    let toggle = team_id.clone();
    list.child(
        row()
            .key(format!("team-hidden-{team_id}"))
            .w_full()
            .h(CHANNEL_ROW_H)
            .pl(CHANNEL_INDENT)
            .pr(10.0)
            .center_y()
            .radius(8.0)
            .hover(tone(p.row_hover))
            .on_press(move |s: &mut UiState<A>| {
                let revealed = &mut s.chatlist.channels.revealed;
                if !revealed.remove(&toggle) {
                    revealed.insert(toggle.clone());
                }
            })
            .child(
                text(if revealed {
                    tr("sidebar.see_fewer_channels")
                } else {
                    tr("sidebar.see_all_channels")
                })
                .font(ts(13.5, 400.0))
                .color(tone(p.accent_text)),
            ),
    )
}

fn channel_row<A: Actions + 'static>(
    app: &AppState,
    entry: &SidebarTeam,
    channel: &ChannelRecord,
    style: NameStyle,
    selected: bool,
) -> El {
    let p = active_palette();
    let (font, color) = name_font(style, 13.5);
    let (open, menu) = (channel.id.clone(), channel.id.clone());
    let mut r = row()
        .key(format!("channel-{}", channel.id))
        .w_full()
        .h(CHANNEL_ROW_H)
        .pl(CHANNEL_INDENT)
        .pr(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .hover(tone(p.row_hover))
        .hover_group()
        .label(channel.name.clone())
        .on_press_tx(move |s: &mut UiState<A>, tx: &mut Tx| open_chat(s, &open, tx))
        .on_secondary_press(move |s: &mut UiState<A>, at, _| {
            crate::team_menu::open(s, &menu, true, at.x, at.y)
        })
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .center_y()
                .child(
                    text(channel.name.clone())
                        .font(font)
                        .color(color)
                        .truncate()
                        .min_w(0.0),
                )
                .children(is_private_channel(channel).then(|| {
                    sym("lock", 14.0)
                        .color(tone(p.text_muted))
                        .label(tr("rune.private_channel"))
                })),
        )
        .children(notification_badge(
            entry.channel_notifications(&channel.id).level,
        ))
        .child(
            text(channel_time(channel))
                .font(ts(11.0, 400.0))
                .color(tone(p.text_muted)),
        )
        .children(channel_badge(entry, &channel.id).map(mention_badge))
        .children(app.running_meeting(&channel.id).is_some().then(live_camera))
        .child(crate::team_menu::more::<A>(&channel.id, true));
    if selected {
        r = r.fill(tone(p.surface_raised));
    }
    r
}

/// A pinned channel, or one the user put in a chat section: the team picture, the channel and
/// its team, as GPUI's `channel_row`. One line when `compact`.
fn channel_card<A: Actions + 'static>(
    s: &UiState<A>,
    app: &AppState,
    entry: &SidebarTeam,
    channel: &ChannelRecord,
    compact: bool,
) -> El {
    let p = active_palette();
    let selected = s.selected.as_deref() == Some(channel.id.as_str());
    let unread = channel_shows_unread(entry, channel);
    let (font, color) = name_font(channel_name_style(unread, true, selected), 13.5);
    let badge = channel_badge(entry, &channel.id);
    let (open, menu) = (channel.id.clone(), channel.id.clone());
    let title = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(channel.name.clone())
                .font(font)
                .color(color)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .children(notification_badge(
            entry.channel_notifications(&channel.id).level,
        ))
        .child(
            text(channel_time(channel))
                .font(ts(11.0, 400.0))
                .color(tone(if unread { p.accent_text } else { p.text_muted })),
        )
        .children(compact.then(|| badge.map(mention_badge)).flatten());
    let mut lines = col().grow(1.0).min_w(0.0).gap(1.0).child(title);
    if !compact {
        lines = lines.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(entry.team.name.clone())
                        .font(ts(12.0, 400.0))
                        .color(tone(p.text_muted))
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .children(badge.map(mention_badge)),
        );
    }
    let mut card = row()
        .w_full()
        .h(if compact { CHANNEL_ROW_H } else { PINNED_ROW_H })
        .px(10.0)
        .gap(12.0)
        .center_y()
        .radius(8.0)
        .hover(tone(p.row_hover))
        .label(channel.name.clone())
        .on_press_tx(move |s: &mut UiState<A>, tx: &mut Tx| open_chat(s, &open, tx))
        .on_secondary_press(move |s: &mut UiState<A>, at, _| {
            crate::team_menu::open(s, &menu, true, at.x, at.y)
        })
        .child(crate::avatar::team(
            s,
            &entry.team.name,
            &entry.team.id,
            if compact { 20.0 } else { 28.0 },
        ))
        .child(lines)
        .children(app.running_meeting(&channel.id).is_some().then(live_camera));
    if selected {
        card = card.fill(tone(p.surface_raised));
    }
    card
}

/// A channel the user filed in a chat section, drawn in the chat list.
pub(crate) fn folder_channel<A: Actions + 'static>(s: &UiState<A>, id: &str, compact: bool) -> El {
    let Some(app) = app(s) else {
        return el();
    };
    let Some(entry) = team_of(Some(app), id) else {
        return el();
    };
    let Some(channel) = entry.channels.iter().find(|channel| channel.id == id) else {
        return el();
    };
    channel_card(s, app, entry, channel, compact)
}

#[cfg(test)]
mod tests {
    use crate::view_chatlist::tests::{click, demo, frame};

    fn teams_screen() -> rune::Runtime<crate::ui::UiState<crate::view_chatlist::tests::Quiet>> {
        let mut rt = demo();
        rt.update(|s, _| crate::screens::navigate(s, crate::screens::Screen::Teams));
        frame(&mut rt);
        rt
    }

    fn first_team(
        rt: &rune::Runtime<crate::ui::UiState<crate::view_chatlist::tests::Quiet>>,
    ) -> store::SidebarTeam {
        rt.state.app.as_ref().unwrap().state.sidebar.teams[0].clone()
    }

    #[test]
    fn teams_start_expanded_and_fold_through_the_shared_state() {
        let mut rt = teams_screen();
        let team = first_team(&rt);
        let channel = format!("channel-{}", team.channels[0].id);
        assert!(rt.find(&channel).is_some(), "teams start expanded");
        click(&mut rt, &format!("team-{}", team.team.id));
        assert!(rt.find(&channel).is_none());
        assert!(
            !rt.state
                .app
                .as_ref()
                .unwrap()
                .state
                .team_expanded(&team.team.id)
        );
    }

    #[test]
    fn header_menu_collapses_every_team_and_marks_channels_read() {
        let mut rt = teams_screen();
        click(&mut rt, "teams-more");
        click(&mut rt, "teams-collapse-all");
        let app = &rt.state.app.as_ref().unwrap().state;
        assert!(
            app.sidebar
                .teams
                .iter()
                .all(|t| !app.team_expanded(&t.team.id))
        );
        click(&mut rt, "teams-more");
        click(&mut rt, "teams-read-all");
        let app = &rt.state.app.as_ref().unwrap().state;
        assert!(
            app.sidebar
                .teams
                .iter()
                .flat_map(|t| &t.channels)
                .all(|c| !c.unread)
        );
    }

    #[test]
    fn unread_pill_keeps_only_unread_channels() {
        let mut rt = teams_screen();
        click(&mut rt, "channel-filter-unread");
        let app = &rt.state.app.as_ref().unwrap().state;
        for entry in &app.sidebar.teams {
            for channel in &entry.channels {
                let shown = rt.find(&format!("channel-{}", channel.id)).is_some();
                if shown {
                    assert!(
                        state::sidebar_model::channel_shows_unread(entry, channel),
                        "{}",
                        channel.name
                    );
                }
            }
        }
    }

    #[test]
    fn new_channel_needs_a_selected_channel_in_a_team_that_allows_it() {
        let mut rt = teams_screen();
        rt.update(|s, _| s.selected = None);
        click(&mut rt, "teams-new");
        click(&mut rt, "teams-new-channel");
        assert!(rt.find("create-channel-dialog").is_none());
        let channel = first_team(&rt).channels[0].id.clone();
        rt.update(|s, _| {
            s.selected = Some(channel);
            s.chatlist.channels.new_items = false;
        });
        frame(&mut rt);
        let allowed = first_team(&rt).rights.add_channel;
        click(&mut rt, "teams-new");
        click(&mut rt, "teams-new-channel");
        assert_eq!(rt.find("create-channel-dialog").is_some(), allowed);
    }
}
