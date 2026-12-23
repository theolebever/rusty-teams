//! Keyboard shortcuts as the GPUI client defines them (`crates/app/src/views/shortcuts.rs`),
//! limited to what Rune has a screen for. `on_key` is the window's fallback key handler: it only
//! sees keys the focused control did not take, so composer formatting and field editing win.

use crate::ui::{HOVER, INK, LINE, MUTED, WHITE, c, text, ts};
use rune::*;

use crate::screens::{Screen, navigate};
use crate::types::Actions;
use crate::ui::{UiState, open_chat};
use crate::view_chatlist::Pill;
use app_backend::ui_locale::tr;
use state::shortcut_table::{Command, Group, SHORTCUTS, Shortcut, display_keys, label_text};
use state::sidebar_model::{Step, step_id, step_unread_id, visible_chat_ids};
use teams_core::ForcedKind;

/// State of the keyboard-driven surfaces. `Default` is the closed, scrolled-to-end state.
#[derive(Default)]
pub struct NavState {
    pub meet_more: bool,
    pub settings_more: bool,
    pub switcher: Option<crate::switcher::Switcher>,
    pub find: crate::find::Find,
    pub shortcuts_open: bool,
    /// The shortcuts dialog's search text.
    pub shortcuts_query: TextEdit,
    /// Set by Ctrl+N; the new-chat view takes the flag with `take_new_chat_request`.
    pub new_chat_requested: bool,
    /// The last message row is out of view, so "Jump to latest" shows.
    pub scrolled_up: bool,
    pub anchors: std::collections::HashMap<String, String>,
    pub pending_anchor: Option<String>,
    pub notification_target: Option<(String, String)>,
    pub pending_read: bool,
    /// Conversation ids, most recent first.
    pub(crate) recent: Vec<String>,
}

impl NavState {
    pub fn touch(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_owned());
        self.recent.truncate(20);
    }

    #[cfg(test)]
    fn take_new_chat_request(&mut self) -> bool {
        std::mem::take(&mut self.new_chat_requested)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    ZoomIn,
    ZoomOut,
    ZoomReset,
    FilterChats,
    Switcher,
    NewChat,
    Shortcuts,
    Screen(Screen),
    /// Alt+Up and Alt+Down, over unread rows only with Ctrl.
    Step(Step, bool),
    Compose,
    Find,
    JumpNewest,
    /// Page Up and Page Down in the messages.
    Page(i32),
    Top,
    Presence(teams_core::ForcedKind),
    Saved,
    /// `None` removes every filter.
    Filter(Option<Pill>),
    ReplyToLast,
    ExpandCompose,
    JoinReminder,
    Call(crate::calls::Shortcut),
}

/// What Rune does for a shared shortcut; `None` for the ones it has nothing for yet: the
/// composer's own formatting keys, pop out, Alt+R (Rune tracks no hovered message) and the
/// call-window extras.
fn action(command: Command) -> Option<Action> {
    use crate::calls::Shortcut as Call;
    Some(match command {
        Command::OpenSwitcher => Action::Switcher,
        Command::NewChat => Action::NewChat,
        Command::ShowShortcuts => Action::Shortcuts,
        Command::OpenSettings => Action::Screen(Screen::Settings),
        Command::ZoomIn => Action::ZoomIn,
        Command::ZoomOut => Action::ZoomOut,
        Command::ZoomReset => Action::ZoomReset,
        Command::SetPresenceAvailable => Action::Presence(ForcedKind::Available),
        Command::SetPresenceBusy => Action::Presence(ForcedKind::Busy),
        Command::SetPresenceDoNotDisturb => Action::Presence(ForcedKind::DoNotDisturb),
        Command::SetPresenceBeRightBack => Action::Presence(ForcedKind::BeRightBack),
        Command::SetPresenceAway => Action::Presence(ForcedKind::Away),
        Command::OpenActivity => Action::Screen(Screen::Activity),
        Command::OpenChatsTab => Action::Screen(Screen::Chat),
        Command::OpenChannelsTab => Action::Screen(Screen::Teams),
        Command::OpenCalendar => Action::Screen(Screen::Calendar),
        Command::OpenSaved => Action::Saved,
        Command::OpenCallsTab => Action::Screen(Screen::Calls),
        Command::OpenAgents => Action::Screen(Screen::Agents),
        Command::PreviousConversation => Action::Step(Step::Previous, false),
        Command::NextConversation => Action::Step(Step::Next, false),
        Command::PreviousUnreadConversation => Action::Step(Step::Previous, true),
        Command::NextUnreadConversation => Action::Step(Step::Next, true),
        Command::GoToComposeBox => Action::Compose,
        Command::OpenChatFilter => Action::FilterChats,
        Command::ScrollMessagesPageUp => Action::Page(-1),
        Command::ScrollMessagesPageDown => Action::Page(1),
        Command::ScrollMessagesToTop => Action::Top,
        Command::ScrollMessagesToBottom => Action::JumpNewest,
        Command::FilterUnreadChats => Action::Filter(Some(Pill::Unread)),
        Command::FilterNonMeetingChats => Action::Filter(Some(Pill::Chats)),
        Command::FilterMeetingChats => Action::Filter(Some(Pill::Meetings)),
        Command::FilterMutedChats => Action::Filter(Some(Pill::Muted)),
        Command::ClearChatFilters => Action::Filter(None),
        Command::FindInChat => Action::Find,
        Command::ReplyToLastMessage => Action::ReplyToLast,
        Command::JumpToLastReadOrNewest => Action::JumpNewest,
        Command::ToggleFormatBar => Action::ExpandCompose,
        Command::JoinMeetingFromToast => Action::JoinReminder,
        Command::AcceptCall => Action::Call(Call::Accept(true)),
        Command::AcceptAudioCall => Action::Call(Call::Accept(false)),
        Command::DeclineCall => Action::Call(Call::Decline),
        Command::HangUpCall => Action::Call(Call::Hangup),
        Command::ToggleCallMute => Action::Call(Call::Mute),
        Command::ToggleCallCamera => Action::Call(Call::Camera),
        Command::ToggleCallShare => Action::Call(Call::Share),
        Command::ToggleCallHand => Action::Call(Call::Hand),
        _ => return None,
    })
}

/// A GPUI keystroke (`ctrl-shift-=`) as a Rune chord (`ctrl+shift+equal`). Ctrl reads as the
/// primary key off macOS, and the macOS keys use Cmd, so one table serves both.
fn chord(keys: &str) -> String {
    let (modifiers, key) = match keys.strip_suffix("--") {
        Some(modifiers) => (modifiers, "-"),
        None => keys.rsplit_once('-').unwrap_or(("", keys)),
    };
    let key = match key {
        "-" => "minus",
        "=" => "equal",
        "+" => "plus",
        "," => "comma",
        "." => "period",
        other => other,
    };
    modifiers
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| if part == "cmd" { "mod" } else { part })
        .chain([key])
        .collect::<Vec<_>>()
        .join("+")
}

/// Digits and punctuation follow the US key in their place, as GPUI's `keyboard_layout` binds
/// them: Ctrl+1 is the key labelled 1 also where it types `&` (French) or `+` (Czech). Letters
/// and named keys keep following their label.
fn physical_match(key: &str, mods: Mods, physical: Option<PhysicalKeyCode>) -> bool {
    let chord = chord(key);
    let last = chord.rsplit('+').next().unwrap_or_default();
    let positional = matches!(last, "minus" | "equal" | "comma" | "period")
        || (last.len() == 1 && !last.chars().all(|c| c.is_ascii_alphabetic()));
    let (true, Some(code)) = (positional, physical) else {
        return false;
    };
    let Ok(want) = chord.parse::<rune::Shortcut>() else {
        return false;
    };
    rune::Shortcut::from_physical_key(code, mods).is_ok_and(|got| got == want)
}

/// The combined view has no Channels item on the rail, so the digits after it move up one,
/// as Teams numbers the apps on its bar.
fn rail_key(combined: bool, command: Command, key: &'static str) -> Option<&'static str> {
    if !combined {
        return Some(key);
    }
    Some(match (command, key) {
        (Command::OpenChannelsTab, _) => return None,
        (Command::OpenCalendar, "ctrl-4") => "ctrl-3",
        (Command::OpenCalendar, "cmd-4") => "cmd-3",
        (Command::OpenCallsTab, "ctrl-5") => "ctrl-4",
        (Command::OpenCallsTab, "cmd-5") => "cmd-4",
        (Command::OpenAgents, "ctrl-6") => "ctrl-5",
        (Command::OpenAgents, "cmd-6") => "cmd-5",
        _ => key,
    })
}

/// Every key Rune binds: the shared table's own and alternate keys for the commands it has.
fn bindings(combined: bool) -> impl Iterator<Item = (&'static Shortcut, &'static str, Action)> {
    SHORTCUTS.iter().flat_map(move |shortcut| {
        let action = action(shortcut.command);
        shortcut.all_keys().into_iter().filter_map(move |key| {
            Some((
                shortcut,
                rail_key(combined, shortcut.command, key)?,
                action?,
            ))
        })
    })
}

/// The window's key fallback: wire it as `AppSpec::on_key` and call it from other handlers.
pub fn on_key<A: Actions + 'static>(s: &mut UiState<A>, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.nav.switcher.is_some() && crate::switcher::on_key(s, ev, tx) {
        return true;
    }
    if s.nav.find.open && crate::find::on_key(s, ev, tx) {
        return true;
    }
    let physical = tx.physical_key();
    let Some((_, _, action)) = bindings(crate::view_chatlist::combined(s)).find(|(_, key, _)| {
        Chord::parse(&chord(key)).is_ok_and(|chord| chord.matches_tx(ev, tx))
            || physical_match(key, ev.mods, physical)
    }) else {
        return false;
    };
    run(s, action, tx)
}

fn run<A: Actions + 'static>(s: &mut UiState<A>, action: Action, tx: &mut Tx) -> bool {
    match action {
        Action::ZoomIn => zoom(s, 1),
        Action::ZoomOut => zoom(s, -1),
        Action::ZoomReset => zoom(s, 0),
        Action::Switcher => crate::switcher::open(s, tx),
        Action::FilterChats => {
            close_popups(s);
            navigate(s, Screen::Chat);
            crate::view_chatlist::open_filter(s, tx);
        }
        Action::NewChat => {
            close_popups(s);
            navigate(s, Screen::Chat);
            crate::new_chat::open(s);
            s.nav.new_chat_requested = true;
        }
        Action::Shortcuts => {
            s.nav.shortcuts_open = !s.nav.shortcuts_open;
            s.nav.shortcuts_query.clear();
            if s.nav.shortcuts_open {
                tx.focus("shortcuts-search", false);
            }
        }
        Action::Screen(screen) => {
            close_popups(s);
            crate::screens::navigate_tab(s, screen, tx);
        }
        Action::Step(step, unread) => return step_conversation(s, step, unread, tx),
        Action::Page(pages) => {
            if s.selected.is_none() {
                return false;
            }
            tx.scroll_page("messages", pages);
        }
        Action::Top => {
            if s.selected.is_none() {
                return false;
            }
            tx.scroll_to_y("messages", 0.0);
        }
        Action::Compose => {
            if s.read_only || s.selected.is_none() {
                return false;
            }
            tx.focus("composer-field", false);
        }
        Action::Find => {
            if s.selected.is_none() || !matches!(s.screens.screen, Screen::Chat | Screen::Teams) {
                return false;
            }
            crate::find::open(s, tx);
        }
        Action::JumpNewest => tx.scroll_to_bottom("messages"),
        Action::Presence(kind) => {
            if s.read_only {
                return false;
            }
            crate::status_menu::set_forced(
                s,
                Some(teams_core::ForcedAvailability {
                    kind,
                    expires_at: None,
                }),
            );
        }
        Action::Saved => {
            close_popups(s);
            navigate(s, Screen::Chat);
            s.chatlist.quick_view = Some(crate::quick_views::QuickView::Saved);
            s.chatlist.saved = None;
            s.actions.load_saved();
        }
        Action::Filter(pill) => {
            navigate(s, Screen::Chat);
            match pill {
                Some(pill) => crate::view_chatlist::toggle_filter(s, pill),
                None => s.chatlist.filters.clear(),
            }
        }
        Action::ReplyToLast => {
            let channel = crate::ui::active_target(s).is_some_and(|target| target.channel);
            if channel || s.read_only {
                return false;
            }
            let Some(last) = s.messages.iter().rev().find(|m| !m.system && !m.deleted) else {
                return false;
            };
            s.compose.reply = Some(crate::types::ReplyReference {
                message_id: last.id.clone(),
                sender: last.sender.clone(),
                text: last.text.clone(),
            });
            tx.focus("composer", false);
        }
        Action::ExpandCompose => {
            if s.selected.is_none() || s.read_only {
                return false;
            }
            s.format_open = !s.format_open;
        }
        Action::JoinReminder => return crate::reminders::join(s),
        Action::Call(action) => return crate::calls::shortcut(s, action),
    }
    true
}

pub(crate) fn zoom<A: Actions>(s: &mut UiState<A>, direction: i32) {
    use app_backend::appearance;
    s.appearance.zoom = match direction {
        1 => appearance::zoom_in(s.appearance.zoom),
        -1 => appearance::zoom_out(s.appearance.zoom),
        _ => appearance::DEFAULT_ZOOM,
    };
    s.actions.set_appearance(s.appearance);
    s.toast
        .show(format!("{}%", appearance::zoom_percent(s.appearance.zoom)));
}

fn close_popups<A: Actions>(s: &mut UiState<A>) {
    s.nav.settings_more = false;
    s.nav.meet_more = false;
    s.compose.plus_menu = false;
    s.compose.delivery_menu = false;
    s.nav.switcher = None;
    s.nav.shortcuts_open = false;
}

/// Opens the chat or channel above or below the selected one, in the order the list shows
/// them, as GPUI does: it stops at either end. On the Teams screen it walks the channels.
fn step_conversation<A: Actions>(
    s: &mut UiState<A>,
    step: Step,
    unread: bool,
    tx: &mut Tx,
) -> bool {
    let current = s.selected.clone();
    let target = if s.screens.screen == Screen::Teams && !crate::view_chatlist::combined(s) {
        let Some(app) = crate::view_chatlist::app(s) else {
            return false;
        };
        let ids: Vec<String> = crate::view_channels::visible_ids(s);
        let ids: Vec<&str> = ids
            .iter()
            .map(String::as_str)
            .filter(|id| {
                !unread
                    || Some(*id) == current.as_deref()
                    || state::sidebar_model::channel_unread(&app.sidebar, id)
            })
            .collect();
        step_id(&ids, current.as_deref(), step)
    } else {
        let sections = crate::view_chatlist::sections(s);
        if unread {
            step_unread_id(&sections, current.as_deref(), step)
        } else {
            step_id(&visible_chat_ids(&sections), current.as_deref(), step)
        }
    };
    let Some(id) = target else {
        return false;
    };
    if s.screens.screen != Screen::Teams {
        navigate(s, Screen::Chat);
    }
    open_chat(s, &id, tx);
    true
}

/// The shortcuts dialog and the switcher, drawn over everything at the root of the window.
pub fn overlays<A: Actions + 'static>(s: &UiState<A>) -> Vec<El> {
    let mut out = Vec::new();
    if let Some(editor) = crate::view_composer::link_editor(s) {
        out.push(editor);
    }
    if s.nav.shortcuts_open {
        out.push(dialog::<A>(s));
    }
    if let Some(switcher) = &s.nav.switcher {
        out.push(crate::switcher::view(s, switcher));
    }
    out
}

/// A card pinned near the top of the window; clicking outside or Escape closes it.
pub(crate) fn card<A: Actions + 'static>(
    key: &str,
    width: f32,
    body: El,
    close: fn(&mut UiState<A>),
) -> El {
    col()
        .key(key.to_owned())
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .pt(72.0)
        .modal(true, close)
        .child(
            col()
                .w(width)
                .max_h(520.0)
                .radius(8.0)
                .border(1.0, c(LINE))
                .fill(c(WHITE))
                .child(body),
        )
}

fn dialog<A: Actions + 'static>(s: &UiState<A>) -> El {
    let query = s.nav.shortcuts_query.text.trim().to_lowercase();
    let mut list = col().w_full().px(16.0).pb(12.0).gap(2.0);
    for group in Group::ALL {
        let mut rows: Vec<(String, String)> = Vec::new();
        for (shortcut, key, _) in bindings(crate::view_chatlist::combined(s)) {
            // The table's own key is the one listed; alternates are bound, not shown.
            let own = rail_key(
                crate::view_chatlist::combined(s),
                shortcut.command,
                shortcut.keys_for_platform(),
            );
            if shortcut.group != group || own != Some(key) || !shortcut.matches_query(&query) {
                continue;
            }
            rows.push((label_text(shortcut.label), display_keys(key)));
        }
        if rows.is_empty() {
            continue;
        }
        list = list.child(
            text(group.title())
                .font(ts(12.0, 600.0))
                .color(c(MUTED))
                .pt(10.0)
                .pb(4.0),
        );
        for (label, keys) in rows {
            list = list.child(
                row()
                    .w_full()
                    .h(28.0)
                    .center_y()
                    .child(text(label).font(ts(13.0, 400.0)).color(c(INK)).grow(1.0))
                    .child(text(keys).font(ts(12.0, 600.0)).color(c(MUTED))),
            );
        }
    }
    let body = col()
        .w_full()
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(48.0)
                .px(16.0)
                .center_y()
                .child(
                    text(tr("shortcuts.title"))
                        .font(ts(16.0, 600.0))
                        .color(c(INK))
                        .grow(1.0),
                )
                .child(
                    row()
                        .key("shortcuts-close")
                        .size(28.0, 28.0)
                        .center()
                        .radius(6.0)
                        .hover(c(HOVER))
                        .label(tr("common.close"))
                        .on_press(|s: &mut UiState<A>| s.nav.shortcuts_open = false)
                        .child(crate::icons::sym("close", 16.0).color(c(MUTED))),
                ),
        )
        .child(
            row().w_full().px(16.0).pb(8.0).child(
                text_input(&s.nav.shortcuts_query, ts(13.0, 400.0))
                    .key("shortcuts-search")
                    .label(tr("shortcuts.search"))
                    .placeholder(tr("shortcuts.search"), c(MUTED))
                    .color(c(INK))
                    .w_full()
                    .on_edit(|s: &mut UiState<A>| &mut s.nav.shortcuts_query),
            ),
        )
        .child(
            col()
                .key("shortcuts-list")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(list),
        );
    card("shortcuts-dialog", 520.0, body, |s: &mut UiState<A>| {
        s.nav.shortcuts_open = false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ChatRow, MessageRow, SendTarget, Update};
    use rune::{Env, Runtime};
    use std::cell::RefCell;

    #[derive(Default)]
    pub(crate) struct Fake {
        pub calls: RefCell<Vec<String>>,
    }

    impl Actions for Fake {
        fn open(&self, id: &str) {
            self.calls.borrow_mut().push(format!("open {id}"));
        }
        fn send(&self, _: SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
        fn load_older(&self, id: &str) {
            self.calls.borrow_mut().push(format!("older {id}"));
        }
        fn call_command(&self, command: calling::CallCommand) {
            self.calls.borrow_mut().push(format!("call {command:?}"));
        }
    }

    fn chat(id: &str, title: &str, unread: bool) -> ChatRow {
        ChatRow {
            id: id.into(),
            title: title.into(),
            preview: String::new(),
            unread,
            when: String::new(),
        }
    }

    fn msg(i: usize, text: &str) -> MessageRow {
        MessageRow {
            forwarded: false,
            importance: Default::default(),
            created_at: Default::default(),
            sender_id: None,
            system: false,
            id: format!("m{i}"),
            reply_to_id: None,
            deleted: false,
            can_delete: false,
            reactions: vec![],
            sender: "Ada".into(),
            when: "14:06".into(),
            text: text.into(),
            mine: false,
            media: Default::default(),
        }
    }

    pub(crate) fn rt() -> Runtime<UiState<Fake>> {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut rt = Runtime::new(
            UiState::new(Fake::default()),
            crate::ui::view::<Fake>,
            (1000.0, 700.0),
            env,
        );
        rt.on_key = Some(on_key::<Fake>);
        rt.update(|s, _| {
            s.apply(Update::Chats(vec![
                chat("a", "Alpha", false),
                chat("b", "Bravo", true),
                chat("c", "Charlie", false),
            ]));
            s.selected = Some("a".into());
            s.apply(Update::Messages {
                conversation_id: "a".into(),
                rows: (0..80)
                    .map(|i| {
                        msg(
                            i,
                            &format!("note {i} {}", if i % 20 == 5 { "needle" } else { "hay" }),
                        )
                    })
                    .collect(),
            });
        });
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    pub(crate) fn press(rt: &mut Runtime<UiState<Fake>>, key: Key, mods: Mods) {
        rt.key(KeyEvent { key, mods });
        rt.frame(1.0 / 60.0);
        rt.frame(2.0 / 60.0);
    }

    pub(crate) fn ctrl() -> Mods {
        Mods {
            cmd: true,
            ctrl: true,
            ..Default::default()
        }
    }

    pub(crate) fn type_text(rt: &mut Runtime<UiState<Fake>>, text: &str) {
        press(rt, Key::Text(text.into()), Mods::default());
    }

    #[test]
    fn find_matches_unicode_and_ignores_deleted_and_system_messages() {
        let rows = vec![
            msg(0, "ÉCOLE"),
            MessageRow {
                deleted: true,
                ..msg(1, "école")
            },
            MessageRow {
                system: true,
                ..msg(2, "école")
            },
            msg(3, "une école"),
        ];
        assert_eq!(crate::find::matches(&rows, " École "), vec![0, 3]);
        assert!(crate::find::matches(&rows, "  ").is_empty());
    }

    #[test]
    fn every_chord_parses() {
        for combined in [false, true] {
            for (_, key, _) in bindings(combined) {
                assert!(Chord::parse(&chord(key)).is_ok(), "{key}");
            }
        }
        assert_eq!(chord("ctrl-shift-="), "ctrl+shift+equal");
        assert_eq!(chord("ctrl--"), "ctrl+minus");
        assert_eq!(chord("cmd-,"), "mod+comma");
        assert_eq!(chord("alt-up"), "alt+up");
    }

    #[test]
    fn calendar_follows_its_rail_position() {
        let mut rt = demo();
        for (combined, key) in [(false, '4'), (true, '3')] {
            rt.update(|s, _| {
                crate::view_chatlist::update(s, |state, cx| {
                    state.set_chat_section(teams_core::ChatSection::CombinedView, combined, cx)
                })
            });
            press(&mut rt, Key::Command(key), ctrl());
            assert_eq!(rt.state.screens.screen, Screen::Calendar);
            press(&mut rt, Key::Command('2'), ctrl());
        }
    }

    #[test]
    fn ctrl_digits_switch_screens() {
        let mut rt = rt();
        press(&mut rt, Key::Command('5'), ctrl());
        assert_eq!(rt.state.screens.screen, Screen::Calls);
        press(&mut rt, Key::Command('1'), ctrl());
        assert_eq!(rt.state.screens.screen, Screen::Activity);
        press(&mut rt, Key::Command('2'), ctrl());
        assert_eq!(rt.state.screens.screen, Screen::Chat);
    }

    #[test]
    fn presence_saved_filter_and_reply_shortcuts() {
        let mut rt = rt();
        let alt_shift = Mods {
            alt: true,
            shift: true,
            ..Default::default()
        };
        press(&mut rt, Key::Text("y".into()), alt_shift);
        assert_eq!(
            rt.state.own.status.forced.map(|forced| forced.kind),
            Some(ForcedKind::Busy)
        );
        press(
            &mut rt,
            Key::Command('4'),
            Mods {
                shift: true,
                ..ctrl()
            },
        );
        assert!(rt.state.chatlist.quick_view == Some(crate::quick_views::QuickView::Saved));
        let ctrl_alt = Mods {
            alt: true,
            ..ctrl()
        };
        press(&mut rt, Key::Command('u'), ctrl_alt);
        assert!(rt.state.chatlist.filters.contains(&Pill::Unread));
        press(&mut rt, Key::Command('z'), ctrl_alt);
        assert!(rt.state.chatlist.filters.is_empty());
        press(&mut rt, Key::Text("r".into()), alt_shift);
        assert_eq!(
            rt.state
                .compose
                .reply
                .as_ref()
                .map(|reply| reply.message_id.as_str()),
            Some("m79")
        );
    }

    #[test]
    fn ctrl_e_opens_the_switcher() {
        let mut rt = rt();
        press(&mut rt, Key::Command('e'), ctrl());
        assert!(rt.state.nav.switcher.is_some());
        type_text(&mut rt, "bra");
        assert_eq!(
            rt.state.nav.switcher.as_ref().map(|s| s.edit.text.as_str()),
            Some("bra")
        );
    }

    fn demo() -> Runtime<UiState<Fake>> {
        let mut rt = crate::view_chatlist::tests::hosted(Fake::default());
        rt.on_key = Some(on_key::<Fake>);
        rt
    }

    fn alt() -> Mods {
        Mods {
            alt: true,
            ..Default::default()
        }
    }

    #[test]
    fn alt_arrows_follow_the_visible_order_and_stop_at_the_ends() {
        let mut rt = demo();
        let sections = crate::view_chatlist::sections(&rt.state);
        let ids: Vec<String> = visible_chat_ids(&sections)
            .into_iter()
            .map(str::to_owned)
            .collect();
        press(&mut rt, Key::Down, alt());
        assert_eq!(rt.state.selected.as_deref(), Some(ids[0].as_str()));
        press(&mut rt, Key::Down, alt());
        assert_eq!(rt.state.selected.as_deref(), Some(ids[1].as_str()));
        press(&mut rt, Key::Up, alt());
        press(&mut rt, Key::Up, alt());
        assert_eq!(
            rt.state.selected.as_deref(),
            Some(ids[0].as_str()),
            "Alt+Up stops at the first chat"
        );
    }

    #[test]
    fn ctrl_alt_arrows_visit_only_unread_chats() {
        let mut rt = demo();
        press(
            &mut rt,
            Key::Down,
            Mods {
                ctrl: true,
                ..alt()
            },
        );
        let selected = rt.state.selected.clone().expect("an unread chat");
        let item = crate::view_chatlist::sections(&rt.state)
            .into_iter()
            .flat_map(|section| section.items)
            .find(|item| item.id == selected)
            .expect("the selected row");
        assert!(item.unread.is_unread(), "{selected} is read");
    }

    #[test]
    fn alt_arrows_walk_the_channels_on_the_teams_screen() {
        let mut rt = demo();
        rt.update(|s, _| navigate(s, Screen::Teams));
        crate::view_chatlist::tests::frame(&mut rt);
        let ids = crate::view_channels::visible_ids(&rt.state);
        press(&mut rt, Key::Down, alt());
        assert_eq!(rt.state.selected.as_deref(), Some(ids[0].as_str()));
        assert_eq!(rt.state.screens.screen, Screen::Teams);
        press(&mut rt, Key::Down, alt());
        assert_eq!(rt.state.selected.as_deref(), Some(ids[1].as_str()));
    }

    #[test]
    fn digits_follow_the_key_position_on_other_layouts() {
        // French AZERTY: the key labelled 1 types "&".
        assert!(physical_match(
            "ctrl-1",
            ctrl(),
            Some(PhysicalKeyCode::Digit1)
        ));
        assert!(physical_match(
            "ctrl-shift-4",
            Mods {
                shift: true,
                ..ctrl()
            },
            Some(PhysicalKeyCode::Digit4)
        ));
        assert!(!physical_match(
            "ctrl-1",
            ctrl(),
            Some(PhysicalKeyCode::Digit2)
        ));
        // Letters keep following their label: Ctrl+A on AZERTY is the key labelled A.
        assert!(!physical_match(
            "ctrl-q",
            ctrl(),
            Some(PhysicalKeyCode::KeyQ)
        ));
    }

    #[test]
    fn shortcuts_dialog_searches_and_uses_localized_groups() {
        let _guard = app_backend::ui_locale::locale_test_lock();
        app_backend::ui_locale::apply_locale("fr");
        let mut rt = rt();
        press(&mut rt, Key::Command('.'), ctrl());
        let has_text = |rt: &Runtime<UiState<Fake>>, text: &str| {
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some(text))
        };
        assert!(has_text(&rt, &Group::Composer.title()));
        assert!(has_text(&rt, &label_text("Raise or lower hand")));
        rt.update(|s, _| s.nav.shortcuts_query = TextEdit::new("ctrl+f"));
        rt.frame(1.0 / 60.0);
        assert!(has_text(&rt, &label_text("Find in chat")));
        assert!(!has_text(&rt, &label_text("Raise or lower hand")));
        app_backend::ui_locale::apply_locale("en");
    }

    #[test]
    fn ctrl_n_raises_the_new_chat_flag_once() {
        let mut rt = rt();
        press(&mut rt, Key::Command('n'), ctrl());
        assert!(rt.state.chatlist.manage.new_chat_open);
        assert!(rt.find("new-chat-query").is_some());
        assert!(rt.state.nav.take_new_chat_request());
        assert!(!rt.state.nav.take_new_chat_request());
    }

    #[test]
    fn mute_shortcut_needs_a_call() {
        let mut rt = rt();
        let mods = Mods {
            shift: true,
            ..ctrl()
        };
        press(&mut rt, Key::Command('m'), mods);
        assert!(
            !rt.state
                .actions
                .calls
                .borrow()
                .iter()
                .any(|c| c.starts_with("call"))
        );
    }

    #[test]
    fn shortcuts_dialog_opens_and_escape_closes_it() {
        let mut rt = rt();
        press(&mut rt, Key::Command('.'), ctrl());
        assert!(rt.state.nav.shortcuts_open);
        assert!(rt.find("shortcuts-dialog").is_some());
        press(&mut rt, Key::Escape, Mods::default());
        assert!(!rt.state.nav.shortcuts_open);
        assert!(rt.find("shortcuts-dialog").is_none());
    }

    #[test]
    fn switcher_filters_and_opens_the_highlighted_chat() {
        let mut rt = rt();
        press(&mut rt, Key::Command('g'), ctrl());
        assert!(rt.find("switcher-input").is_some());
        type_text(&mut rt, "ch");
        press(&mut rt, Key::Enter, Mods::default());
        assert!(rt.state.nav.switcher.is_none());
        assert_eq!(rt.state.selected.as_deref(), Some("c"));
    }

    #[test]
    fn switcher_arrows_move_the_highlight() {
        let mut rt = rt();
        press(&mut rt, Key::Command('g'), ctrl());
        press(&mut rt, Key::Down, Mods::default());
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!(rt.state.selected.as_deref(), Some("b"));
    }

    #[test]
    fn find_steps_through_matches_and_escape_closes() {
        let mut rt = rt();
        press(&mut rt, Key::Command('f'), ctrl());
        assert!(rt.state.nav.find.open);
        type_text(&mut rt, "needle");
        assert_eq!(
            crate::find::matches(&rt.state.messages, "needle"),
            vec![5, 25, 45, 65]
        );
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!(
            rt.state.nav.find.current, 3,
            "the first move lands on the newest match"
        );
        press(&mut rt, Key::Up, Mods::default());
        assert_eq!(rt.state.nav.find.current, 2);
        press(&mut rt, Key::Down, Mods::default());
        assert_eq!(rt.state.nav.find.current, 3);
        click(&mut rt, "find-older");
        assert!(
            rt.state
                .actions
                .calls
                .borrow()
                .contains(&"older a".to_string())
        );
        press(&mut rt, Key::Escape, Mods::default());
        assert!(!rt.state.nav.find.open);
    }

    fn click(rt: &mut Runtime<UiState<Fake>>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn reading_waits_for_a_focused_chat_at_the_latest_message() {
        let mut rt = rt();
        let s = &mut rt.state;
        s.nav.pending_read = true;
        s.window_focused = true;
        s.mark_visible_read(false);
        assert!(s.nav.pending_read);
        s.nav.scrolled_up = true;
        s.mark_visible_read(true);
        assert!(s.nav.pending_read);
        s.nav.scrolled_up = false;
        s.mark_visible_read(true);
        assert!(!s.nav.pending_read);
    }

    #[test]
    fn returning_to_a_chat_centers_the_previous_reading_position() {
        let mut rt = rt();
        rt.update(|_, tx| tx.scroll_to_y("messages", 0.0));
        rt.frame(0.1);
        rt.frame(0.2);
        let anchor = rt.state.nav.anchors["a"].clone();
        let rows = rt.state.messages.clone();
        rt.update(|s, tx| open_chat(s, "b", tx));
        rt.frame(0.3);
        rt.update(|s, tx| {
            crate::screens::go_back(s, tx);
            assert_eq!(s.nav.pending_anchor.as_ref(), Some(&anchor));
            s.apply(Update::Messages {
                conversation_id: "a".into(),
                rows,
            });
            crate::find::restore_position(s, tx);
        });
        rt.frame(0.4);
        rt.frame(0.5);
        assert!(rt.find(&format!("msg-{anchor}")).is_some());
        assert!(rt.state.nav.scrolled_up);
    }

    #[test]
    fn jump_to_latest_shows_after_scrolling_up_and_hides_at_the_end() {
        let mut rt = rt();
        assert!(rt.find("jump-latest").is_none());
        rt.update(|_, tx| tx.scroll_to_y("messages", 0.0));
        rt.frame(3.0 / 60.0);
        rt.frame(4.0 / 60.0);
        assert!(rt.state.nav.scrolled_up);
        assert!(rt.find("jump-latest").is_some());
        click(&mut rt, "jump-latest");
        rt.frame(0.5);
        rt.frame(1.0);
        assert!(!rt.state.nav.scrolled_up);
        assert!(rt.find("jump-latest").is_none());
    }
}
