//! Keyboard shortcuts as the GPUI client defines them (`crates/app/src/views/shortcuts.rs`),
//! limited to what Rune has a screen for. `on_key` is the window's fallback key handler: it only
//! sees keys the focused control did not take, so composer formatting and field editing win.

use crate::ui::{HOVER, INK, LINE, MUTED, WHITE, c, text, ts};
use rune::*;

use crate::screens::{Screen, navigate};
use crate::types::Actions;
use crate::ui::{UiState, open_chat};
use crate::view_chatlist::Pill;
use teams_core::ForcedKind;

/// State of the keyboard-driven surfaces. `Default` is the closed, scrolled-to-end state.
#[derive(Default)]
pub struct NavState {
    pub meet_more: bool,
    pub settings_more: bool,
    pub switcher: Option<crate::switcher::Switcher>,
    pub find: crate::find::Find,
    pub shortcuts_open: bool,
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
enum Group {
    General,
    Navigation,
    Messages,
    Calls,
}

impl Group {
    const ALL: [Group; 4] = [
        Group::General,
        Group::Navigation,
        Group::Messages,
        Group::Calls,
    ];

    fn title(self) -> &'static str {
        match self {
            Group::General => "General",
            Group::Navigation => "Navigation",
            Group::Messages => "Messages and composer",
            Group::Calls => "Calls",
        }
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
    PreviousChat,
    NextChat,
    PreviousUnread,
    NextUnread,
    Compose,
    Find,
    JumpNewest,
    Presence(teams_core::ForcedKind),
    Saved,
    /// `None` removes every filter.
    Filter(Option<Pill>),
    ReplyToLast,
    ExpandCompose,
    JoinReminder,
    Call(crate::calls::Shortcut),
}

struct Shortcut {
    group: Group,
    label: &'static str,
    chord: &'static str,
    action: Action,
}

const fn sc(group: Group, label: &'static str, chord: &'static str, action: Action) -> Shortcut {
    Shortcut {
        group,
        label,
        chord,
        action,
    }
}

// `mod` is Ctrl here and Cmd on macOS. Left out: Alt+R (reply to the message under the
// pointer; Rune tracks no hovered message) and Ctrl+Up (the composer edits on Up already).
const SHORTCUTS: &[Shortcut] = &[
    sc(Group::General, "Zoom in", "mod+plus", Action::ZoomIn),
    sc(Group::General, "Zoom in", "mod+equal", Action::ZoomIn),
    sc(Group::General, "Zoom out", "mod+minus", Action::ZoomOut),
    sc(Group::General, "Reset zoom", "mod+0", Action::ZoomReset),
    sc(
        Group::General,
        "Search chats and messages",
        "mod+e",
        Action::Switcher,
    ),
    sc(
        Group::General,
        "Filter chats",
        "mod+shift+f",
        Action::FilterChats,
    ),
    sc(Group::General, "New chat", "mod+n", Action::NewChat),
    sc(
        Group::General,
        "Keyboard shortcuts",
        "mod+.",
        Action::Shortcuts,
    ),
    sc(
        Group::General,
        "Settings",
        "mod+comma",
        Action::Screen(Screen::Settings),
    ),
    sc(
        Group::General,
        "Set presence status to Available",
        "alt+shift+q",
        Action::Presence(ForcedKind::Available),
    ),
    sc(
        Group::General,
        "Set presence status to Busy",
        "alt+shift+y",
        Action::Presence(ForcedKind::Busy),
    ),
    sc(
        Group::General,
        "Set presence status to Do Not Disturb",
        "alt+shift+u",
        Action::Presence(ForcedKind::DoNotDisturb),
    ),
    sc(
        Group::General,
        "Set presence status to Be Right Back",
        "alt+shift+k",
        Action::Presence(ForcedKind::BeRightBack),
    ),
    sc(
        Group::General,
        "Set presence status to Away",
        "alt+shift+w",
        Action::Presence(ForcedKind::Away),
    ),
    sc(
        Group::Navigation,
        "Open Activity",
        "mod+1",
        Action::Screen(Screen::Activity),
    ),
    sc(
        Group::Navigation,
        "Show Chats",
        "mod+2",
        Action::Screen(Screen::Chat),
    ),
    sc(
        Group::Navigation,
        "Show Teams",
        "mod+3",
        Action::Screen(Screen::Teams),
    ),
    sc(
        Group::Navigation,
        "Open Saved",
        "mod+shift+4",
        Action::Saved,
    ),
    sc(
        Group::Navigation,
        "Open Calendar",
        "mod+4",
        Action::Screen(Screen::Calendar),
    ),
    sc(
        Group::Navigation,
        "Show Calls",
        "mod+5",
        Action::Screen(Screen::Calls),
    ),
    sc(
        Group::Navigation,
        "Open Agents",
        "mod+6",
        Action::Screen(Screen::Agents),
    ),
    sc(
        Group::Navigation,
        "Previous chat",
        "alt+up",
        Action::PreviousChat,
    ),
    sc(Group::Navigation, "Next chat", "alt+down", Action::NextChat),
    sc(
        Group::Navigation,
        "Previous unread chat",
        "ctrl+alt+up",
        Action::PreviousUnread,
    ),
    sc(
        Group::Navigation,
        "Next unread chat",
        "ctrl+alt+down",
        Action::NextUnread,
    ),
    sc(
        Group::Navigation,
        "Go to a specific chat or channel",
        "mod+g",
        Action::Switcher,
    ),
    sc(
        Group::Navigation,
        "Go to a specific chat or channel",
        "ctrl+tab",
        Action::Switcher,
    ),
    sc(
        Group::Navigation,
        "Go to compose box",
        "mod+r",
        Action::Compose,
    ),
    sc(
        Group::Navigation,
        "Filter chat list by unread chats only",
        "ctrl+alt+u",
        Action::Filter(Some(Pill::Unread)),
    ),
    sc(
        Group::Navigation,
        "Filter chat list by chats only",
        "ctrl+alt+c",
        Action::Filter(Some(Pill::Chats)),
    ),
    sc(
        Group::Navigation,
        "Filter chat list by meeting chats only",
        "ctrl+alt+b",
        Action::Filter(Some(Pill::Meetings)),
    ),
    sc(
        Group::Navigation,
        "Filter chat list by muted chats only",
        "ctrl+alt+q",
        Action::Filter(Some(Pill::Muted)),
    ),
    sc(
        Group::Navigation,
        "Remove all filters in the chat list",
        "ctrl+alt+z",
        Action::Filter(None),
    ),
    sc(Group::Messages, "Find in chat", "mod+f", Action::Find),
    sc(
        Group::Messages,
        "Jump to newest message",
        "mod+j",
        Action::JumpNewest,
    ),
    sc(
        Group::Messages,
        "Reply to the last message",
        "alt+shift+r",
        Action::ReplyToLast,
    ),
    sc(
        Group::Messages,
        "Expand compose box",
        "mod+shift+x",
        Action::ExpandCompose,
    ),
    sc(
        Group::Calls,
        "Join the meeting from its reminder",
        "mod+shift+j",
        Action::JoinReminder,
    ),
    sc(
        Group::Calls,
        "Mute or unmute",
        "mod+shift+m",
        Action::Call(crate::calls::Shortcut::Mute),
    ),
    sc(
        Group::Calls,
        "Turn camera on or off",
        "mod+shift+o",
        Action::Call(crate::calls::Shortcut::Camera),
    ),
    sc(
        Group::Calls,
        "Hang up or leave",
        "mod+shift+h",
        Action::Call(crate::calls::Shortcut::Hangup),
    ),
    sc(
        Group::Calls,
        "Raise or lower hand",
        "mod+shift+k",
        Action::Call(crate::calls::Shortcut::Hand),
    ),
    sc(
        Group::Calls,
        "Share or stop sharing",
        "mod+shift+e",
        Action::Call(crate::calls::Shortcut::Share),
    ),
    sc(
        Group::Calls,
        "Accept video call",
        "mod+shift+a",
        Action::Call(crate::calls::Shortcut::Accept(true)),
    ),
    sc(
        Group::Calls,
        "Accept audio call",
        "mod+shift+s",
        Action::Call(crate::calls::Shortcut::Accept(false)),
    ),
    sc(
        Group::Calls,
        "Decline call",
        "mod+shift+d",
        Action::Call(crate::calls::Shortcut::Decline),
    ),
];

/// "mod+shift+4" as "Ctrl+Shift+4".
fn display(chord: &str) -> String {
    chord
        .split('+')
        .map(|part| match part {
            "mod" => "Ctrl".to_owned(),
            "comma" => ",".to_owned(),
            other => {
                let mut chars = other.chars();
                chars
                    .next()
                    .map(|first| first.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn shortcuts(combined: bool) -> impl Iterator<Item = Shortcut> {
    SHORTCUTS.iter().filter_map(move |shortcut| {
        let chord = match (combined, shortcut.action) {
            (true, Action::Screen(Screen::Teams)) => return None,
            (true, Action::Screen(Screen::Calendar)) => "mod+3",
            (true, Action::Screen(Screen::Calls)) => "mod+4",
            (true, Action::Screen(Screen::Agents)) => "mod+5",
            _ => shortcut.chord,
        };
        Some(Shortcut { chord, ..*shortcut })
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
    let Some(shortcut) = shortcuts(s.chatlist.combined)
        .find(|shortcut| Chord::parse(shortcut.chord).is_ok_and(|chord| chord.matches_tx(ev, tx)))
    else {
        return false;
    };
    run(s, shortcut.action, tx)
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
        Action::Shortcuts => s.nav.shortcuts_open = !s.nav.shortcuts_open,
        Action::Screen(screen) => {
            close_popups(s);
            crate::screens::navigate_tab(s, screen, tx);
        }
        Action::PreviousChat => step_chat(s, -1, false, tx),
        Action::NextChat => step_chat(s, 1, false, tx),
        Action::PreviousUnread => step_chat(s, -1, true, tx),
        Action::NextUnread => step_chat(s, 1, true, tx),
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

/// Opens the previous or next chat of the list, only unread ones when `unread`. From a selection
/// outside the list it starts at the first (or last) chat.
fn step_chat<A: Actions>(s: &mut UiState<A>, delta: isize, unread: bool, tx: &mut Tx) {
    let ids: Vec<String> = crate::view_chatlist::filtered_chats(s)
        .into_iter()
        .map(|i| &s.chats[i])
        .filter(|chat| !unread || chat.unread || Some(chat.id.as_str()) == s.selected.as_deref())
        .map(|chat| chat.id.clone())
        .collect();
    let at = ids.iter().position(|id| Some(id) == s.selected.as_ref());
    let len = ids.len() as isize;
    if len == 0 {
        return;
    }
    let next = match at {
        Some(at) => (at as isize + delta).rem_euclid(len),
        None if delta > 0 => 0,
        None => len - 1,
    };
    let id = &ids[next as usize];
    if Some(id) == s.selected.as_ref() {
        return;
    }
    navigate(s, Screen::Chat);
    open_chat(s, id, tx);
}

/// The shortcuts dialog and the switcher, drawn over everything at the root of the window.
pub fn overlays<A: Actions + 'static>(s: &UiState<A>) -> Vec<El> {
    let mut out = Vec::new();
    if let Some(editor) = crate::view_composer::link_editor(s) {
        out.push(editor);
    }
    if s.nav.shortcuts_open {
        out.push(dialog::<A>(s.chatlist.combined));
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

fn dialog<A: Actions + 'static>(combined: bool) -> El {
    let mut list = col().w_full().px(16.0).pb(12.0).gap(2.0);
    for group in Group::ALL {
        list = list.child(
            text(group.title())
                .font(ts(12.0, 600.0))
                .color(c(MUTED))
                .pt(10.0)
                .pb(4.0),
        );
        for shortcut in shortcuts(combined).filter(|shortcut| shortcut.group == group) {
            list = list.child(
                row()
                    .w_full()
                    .h(28.0)
                    .center_y()
                    .child(
                        text(shortcut.label)
                            .font(ts(13.0, 400.0))
                            .color(c(INK))
                            .grow(1.0),
                    )
                    .child(
                        text(display(shortcut.chord))
                            .font(ts(12.0, 600.0))
                            .color(c(MUTED)),
                    ),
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
                    text("Keyboard shortcuts")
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
                        .on_press(|s: &mut UiState<A>| s.nav.shortcuts_open = false)
                        .child(crate::icons::sym("close", 16.0).color(c(MUTED))),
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
        for shortcut in SHORTCUTS {
            assert!(Chord::parse(shortcut.chord).is_ok(), "{}", shortcut.chord);
        }
        assert_eq!(display("mod+shift+4"), "Ctrl+Shift+4");
        assert_eq!(display("mod+comma"), "Ctrl+,");
    }

    #[test]
    fn calendar_follows_its_rail_position() {
        let mut rt = rt();
        for (combined, key) in [(false, '4'), (true, '3')] {
            rt.update(|s, _| s.chatlist.combined = combined);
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

    #[test]
    fn alt_arrows_walk_the_chat_list() {
        let mut rt = rt();
        let alt = Mods {
            alt: true,
            ..Default::default()
        };
        press(&mut rt, Key::Down, alt);
        assert_eq!(rt.state.selected.as_deref(), Some("b"));
        press(&mut rt, Key::Up, alt);
        press(&mut rt, Key::Up, alt);
        assert_eq!(rt.state.selected.as_deref(), Some("c"));
        assert!(
            rt.state
                .actions
                .calls
                .borrow()
                .contains(&"open b".to_string())
        );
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
