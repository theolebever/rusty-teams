use gpui_kit::component::input::Enter;
use gpui_kit::*;

use crate::keyboard_layout::{self, LayoutBinding};

use super::actions::{
    COMPOSER_KEY_CONTEXT as COMPOSER_CONTEXT, EditLastMessage, EditLink, InsertTableLine, NewChat,
    OpenSwitcher, PastePlainText, RemoveTableLine, ReplyToHovered, ScheduleSend, SetHeading1,
    SetHeading2, SetHeading3, SetParagraph, ToggleBold, ToggleCallMute, ToggleCode,
    ToggleCodeBlock, ToggleFormatBar, ToggleItalic, ToggleQuote, ToggleStrike, ToggleSubscript,
    ToggleSuperscript, ToggleUnderline,
};

const TEXT_FIELD_CONTEXT: &str = "Input";
const COMPOSER_TEXT_FIELD_CONTEXT: &str = "Composer > Input";
const OUTSIDE_COMPOSER_CONTEXT: &str = "!Composer";
const OUTSIDE_TEXT_FIELD_CONTEXT: &str = "!Input && !Composer";

actions!(
    teams,
    [
        OpenActivity,
        OpenChatsTab,
        OpenChannelsTab,
        OpenSaved,
        OpenCalendar,
        OpenCallsTab,
        OpenAgents,
        OpenChatFilter,
        PopOutSelectedChat,
        FindInChat,
        FilterUnreadChats,
        FilterNonMeetingChats,
        FilterMeetingChats,
        FilterMutedChats,
        ClearChatFilters,
        PreviousConversation,
        NextConversation,
        JumpToLastReadOrNewest,
        ScrollMessagesPageUp,
        ScrollMessagesPageDown,
        ScrollMessagesToTop,
        ScrollMessagesToBottom,
        GoToComposeBox,
        ReplyToLastMessage,
        PreviousUnreadConversation,
        NextUnreadConversation,
        SetPresenceAvailable,
        SetPresenceBusy,
        SetPresenceDoNotDisturb,
        SetPresenceBeRightBack,
        SetPresenceAway,
        AcceptAudioCall,
        ToggleBackgroundBlur,
        ToggleLiveCaptions,
        AcceptCall,
        DeclineCall,
        JoinMeetingFromToast,
        HangUpCall,
        ToggleCallCamera,
        ToggleCallShare,
        ToggleCallHand,
        OpenLobbyList,
        StartAudioCall,
        StartVideoCall,
        ToggleCallFullscreen,
        PushToTalk,
        ZoomShareIn,
        ZoomShareOut,
        ZoomShareReset,
        PanShareUp,
        PanShareDown,
        PanShareLeft,
        PanShareRight,
        ShowShortcuts,
        OpenSettings,
        ZoomIn,
        ZoomOut,
        ZoomReset
    ]
);

pub use crate::shortcut_table::{
    Command, Group, PUSH_TO_TALK_LABEL, SHORTCUTS, Scope, Shortcut, display_keys, keys_for_label,
    label_text, shortcuts_in,
};

/// Push to talk lasts while Ctrl, or Option on a Mac, is held with Space.
pub fn push_to_talk_modifier_held(modifiers: &Modifiers) -> bool {
    modifiers.control || (cfg!(target_os = "macos") && modifiers.alt)
}

/// The GPUI action a shortcut runs.
fn action(command: Command) -> Box<dyn Action> {
    match command {
        Command::SendExpanded => Box::new(Enter {
            secondary: true,
            shift: false,
        }),
        Command::OpenSwitcher => Box::new(OpenSwitcher),
        Command::NewChat => Box::new(NewChat),
        Command::PopOutSelectedChat => Box::new(PopOutSelectedChat),
        Command::ShowShortcuts => Box::new(ShowShortcuts),
        Command::OpenSettings => Box::new(OpenSettings),
        Command::ZoomIn => Box::new(ZoomIn),
        Command::ZoomOut => Box::new(ZoomOut),
        Command::ZoomReset => Box::new(ZoomReset),
        Command::SetPresenceAvailable => Box::new(SetPresenceAvailable),
        Command::SetPresenceBusy => Box::new(SetPresenceBusy),
        Command::SetPresenceDoNotDisturb => Box::new(SetPresenceDoNotDisturb),
        Command::SetPresenceBeRightBack => Box::new(SetPresenceBeRightBack),
        Command::SetPresenceAway => Box::new(SetPresenceAway),
        Command::OpenActivity => Box::new(OpenActivity),
        Command::OpenChatsTab => Box::new(OpenChatsTab),
        Command::OpenChannelsTab => Box::new(OpenChannelsTab),
        Command::OpenCalendar => Box::new(OpenCalendar),
        Command::OpenSaved => Box::new(OpenSaved),
        Command::OpenCallsTab => Box::new(OpenCallsTab),
        Command::OpenAgents => Box::new(OpenAgents),
        Command::PreviousConversation => Box::new(PreviousConversation),
        Command::NextConversation => Box::new(NextConversation),
        Command::PreviousUnreadConversation => Box::new(PreviousUnreadConversation),
        Command::NextUnreadConversation => Box::new(NextUnreadConversation),
        Command::GoToComposeBox => Box::new(GoToComposeBox),
        Command::OpenChatFilter => Box::new(OpenChatFilter),
        Command::ScrollMessagesPageUp => Box::new(ScrollMessagesPageUp),
        Command::ScrollMessagesPageDown => Box::new(ScrollMessagesPageDown),
        Command::ScrollMessagesToTop => Box::new(ScrollMessagesToTop),
        Command::ScrollMessagesToBottom => Box::new(ScrollMessagesToBottom),
        Command::FilterUnreadChats => Box::new(FilterUnreadChats),
        Command::FilterNonMeetingChats => Box::new(FilterNonMeetingChats),
        Command::FilterMeetingChats => Box::new(FilterMeetingChats),
        Command::FilterMutedChats => Box::new(FilterMutedChats),
        Command::ClearChatFilters => Box::new(ClearChatFilters),
        Command::FindInChat => Box::new(FindInChat),
        Command::ReplyToHovered => Box::new(ReplyToHovered),
        Command::ReplyToLastMessage => Box::new(ReplyToLastMessage),
        Command::EditLastMessage => Box::new(EditLastMessage),
        Command::JumpToLastReadOrNewest => Box::new(JumpToLastReadOrNewest),
        Command::ToggleBold => Box::new(ToggleBold),
        Command::ToggleItalic => Box::new(ToggleItalic),
        Command::ToggleUnderline => Box::new(ToggleUnderline),
        Command::ToggleFormatBar => Box::new(ToggleFormatBar),
        Command::ToggleStrike => Box::new(ToggleStrike),
        Command::ToggleSuperscript => Box::new(ToggleSuperscript),
        Command::ToggleSubscript => Box::new(ToggleSubscript),
        Command::ToggleCode => Box::new(ToggleCode),
        Command::EditLink => Box::new(EditLink),
        Command::PastePlainText => Box::new(PastePlainText),
        Command::ScheduleSend => Box::new(ScheduleSend),
        Command::InsertTableLine => Box::new(InsertTableLine),
        Command::RemoveTableLine => Box::new(RemoveTableLine),
        Command::ToggleCodeBlock => Box::new(ToggleCodeBlock),
        Command::ToggleQuote => Box::new(ToggleQuote),
        Command::SetHeading1 => Box::new(SetHeading1),
        Command::SetHeading2 => Box::new(SetHeading2),
        Command::SetHeading3 => Box::new(SetHeading3),
        Command::SetParagraph => Box::new(SetParagraph),
        Command::AcceptCall => Box::new(AcceptCall),
        Command::AcceptAudioCall => Box::new(AcceptAudioCall),
        Command::DeclineCall => Box::new(DeclineCall),
        Command::JoinMeetingFromToast => Box::new(JoinMeetingFromToast),
        Command::HangUpCall => Box::new(HangUpCall),
        Command::ToggleCallMute => Box::new(ToggleCallMute),
        Command::ToggleCallCamera => Box::new(ToggleCallCamera),
        Command::ToggleCallShare => Box::new(ToggleCallShare),
        Command::ToggleCallHand => Box::new(ToggleCallHand),
        Command::ToggleBackgroundBlur => Box::new(ToggleBackgroundBlur),
        Command::ToggleLiveCaptions => Box::new(ToggleLiveCaptions),
        Command::OpenLobbyList => Box::new(OpenLobbyList),
        Command::StartAudioCall => Box::new(StartAudioCall),
        Command::StartVideoCall => Box::new(StartVideoCall),
        Command::ToggleCallFullscreen => Box::new(ToggleCallFullscreen),
        Command::ZoomShareIn => Box::new(ZoomShareIn),
        Command::ZoomShareOut => Box::new(ZoomShareOut),
        Command::ZoomShareReset => Box::new(ZoomShareReset),
        Command::PanShareUp => Box::new(PanShareUp),
        Command::PanShareDown => Box::new(PanShareDown),
        Command::PanShareLeft => Box::new(PanShareLeft),
        Command::PanShareRight => Box::new(PanShareRight),
        Command::PushToTalk => Box::new(PushToTalk),
    }
}

/// Every key and context this shortcut is bound to, in binding order.
fn sources(shortcut: &Shortcut) -> Vec<LayoutBinding> {
    let contexts: &[Option<&'static str>] = match shortcut.scope {
        Scope::Global => &[None],
        Scope::OutsideComposer => &[Some(OUTSIDE_COMPOSER_CONTEXT)],
        Scope::GlobalOverTextFields => &[None, Some(TEXT_FIELD_CONTEXT)],
        Scope::OutsideTextFields => &[Some(OUTSIDE_TEXT_FIELD_CONTEXT)],
        Scope::Composer => &[Some(COMPOSER_CONTEXT)],
    };
    shortcut
        .all_keys()
        .into_iter()
        .flat_map(|keys| {
            contexts.iter().map(move |context| LayoutBinding {
                keys,
                context: *context,
                command: shortcut.command,
                action,
            })
        })
        .collect()
}

pub fn bind_scopes(cx: &mut App, scopes: &[Scope]) {
    let sources = SHORTCUTS
        .iter()
        .filter(|shortcut| scopes.contains(&shortcut.scope))
        .flat_map(sources)
        .collect();
    keyboard_layout::bind(cx, sources);
}

/// Only these keys, not every key bound to the same caret movements (Cmd+Left on
/// macOS is also Home), so the composer can hand them to the message list.
pub fn bind_composer_paging_keys(cx: &mut App) {
    let context = Some(COMPOSER_TEXT_FIELD_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("pageup", ScrollMessagesPageUp, context),
        KeyBinding::new("pagedown", ScrollMessagesPageDown, context),
        KeyBinding::new("home", ScrollMessagesToTop, context),
        KeyBinding::new("end", ScrollMessagesToBottom, context),
    ]);
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gpui_kit::{KeyContext, Keystroke, Modifiers, TestAppContext};

    use super::{
        Group, SHORTCUTS, Scope, Shortcut, display_keys, label_text, push_to_talk_modifier_held,
        shortcuts_in,
    };
    use crate::views::shell::bind_keys;

    fn bound_action(cx: &mut TestAppContext, keys: &str, contexts: &[&str]) -> Option<String> {
        let stack: Vec<KeyContext> = contexts
            .iter()
            .map(|context| KeyContext::parse(context).unwrap())
            .collect();
        let keystroke = Keystroke::parse(keys).unwrap();
        cx.update(|cx| {
            let keymap = cx.key_bindings();
            let (bindings, _) = keymap.borrow().bindings_for_input(&[keystroke], &stack);
            bindings
                .first()
                .map(|binding| binding.action().name().to_owned())
        })
    }

    fn registered(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(bind_keys);
    }

    fn action_name(shortcut: &Shortcut) -> String {
        super::action(shortcut.command).name().to_owned()
    }

    fn action_for(label: &str) -> String {
        action_name(
            SHORTCUTS
                .iter()
                .find(|shortcut| shortcut.label == label)
                .unwrap(),
        )
    }

    #[test]
    fn push_to_talk_lasts_while_its_modifier_is_held() {
        let option = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        assert!(push_to_talk_modifier_held(&Modifiers::control()));
        assert_eq!(
            push_to_talk_modifier_held(&option),
            cfg!(target_os = "macos")
        );
        assert!(!push_to_talk_modifier_held(&Modifiers::shift()));
    }

    #[test]
    fn shortcut_keys_are_displayed_in_french() {
        let _guard = crate::i18n::locale_test_lock();
        app_base::ui_locale::apply_locale("fr");
        assert_eq!(display_keys("ctrl-shift-a"), "Ctrl+Maj+A");
        assert_eq!(display_keys("pageup"), "Page préc.");
        assert_eq!(display_keys("home"), "Début");
        assert_eq!(display_keys("alt-shift--"), "Alt+Maj+Moins");
    }

    #[test]
    fn every_shortcut_label_resolves_in_english_german_and_french() {
        let _guard = crate::i18n::locale_test_lock();
        for locale in ["en", "de", "fr"] {
            app_base::ui_locale::apply_locale(locale);
            for shortcut in SHORTCUTS {
                let text = label_text(shortcut.label);
                assert!(
                    !text.starts_with("shortcuts.label.") && !text.is_empty(),
                    "{locale}: {} resolved to {text}",
                    shortcut.label
                );
                if locale == "en" {
                    assert_eq!(text, shortcut.label);
                }
            }
        }
        assert_eq!(
            label_text("Scroll messages to the top"),
            "Aller au début de la conversation"
        );
    }

    #[gpui_kit::test]
    fn every_listed_shortcut_resolves_to_its_action(cx: &mut TestAppContext) {
        registered(cx);
        for shortcut in SHORTCUTS {
            let contexts: &[&str] = match shortcut.scope {
                Scope::Global | Scope::OutsideComposer => &["AppShell"],
                Scope::GlobalOverTextFields | Scope::OutsideTextFields => &["AppShell"],
                Scope::Composer => &["AppShell", "Composer"],
            };
            assert_eq!(
                bound_action(cx, shortcut.keys, contexts),
                Some(action_name(shortcut)),
                "{} ({})",
                shortcut.label,
                shortcut.keys
            );
        }
    }

    #[gpui_kit::test]
    fn global_shortcuts_survive_typing_in_the_composer(cx: &mut TestAppContext) {
        registered(cx);
        for shortcut in SHORTCUTS
            .iter()
            .filter(|shortcut| shortcut.scope == Scope::GlobalOverTextFields)
        {
            assert_eq!(
                bound_action(cx, shortcut.keys, &["AppShell", "Composer", "Input"]),
                Some(action_name(shortcut)),
                "{} ({})",
                shortcut.label,
                shortcut.keys
            );
        }
    }

    #[gpui_kit::test]
    fn push_to_talk_is_not_bound_while_typing_in_a_text_field(cx: &mut TestAppContext) {
        registered(cx);
        assert!(bound_action(cx, "ctrl-space", &["AppShell"]).is_some());
        assert_eq!(
            bound_action(cx, "ctrl-space", &["AppShell", "Composer", "Input"]),
            None
        );
    }

    #[gpui_kit::test]
    fn composer_link_shortcut_still_beats_the_switcher_while_typing(cx: &mut TestAppContext) {
        registered(cx);
        let typing = ["AppShell", "Composer", "Input"];
        assert_eq!(
            bound_action(cx, "ctrl-k", &typing),
            Some(action_for("Insert link"))
        );
        assert_eq!(
            bound_action(cx, "ctrl-k", &["AppShell"]),
            Some(action_for("Search and switch chats"))
        );
    }

    /// Linux sends Alt+Shift+= as Alt++, with Shift folded into the symbol (US layout).
    #[cfg(target_os = "linux")]
    #[gpui_kit::test]
    fn share_zoom_keys_resolve_as_linux_sends_them(cx: &mut TestAppContext) {
        registered(cx);
        for (keys, label) in [
            ("alt-+", "Zoom in on shared content"),
            ("alt-_", "Zoom out on shared content"),
            ("alt-)", "Reset zoom on shared content"),
        ] {
            assert_eq!(
                bound_action(cx, keys, &["AppShell"]),
                Some(action_for(label)),
                "{keys}"
            );
        }
    }

    /// On a Mac both `keys` and `mac_keys` are bound, so neither may clash.
    #[test]
    fn no_two_shortcuts_share_keys_in_the_same_scope() {
        let mut seen = HashSet::new();
        for shortcut in SHORTCUTS {
            let scope = matches!(shortcut.scope, Scope::Composer);
            for keys in std::iter::once(shortcut.keys).chain(shortcut.mac_keys) {
                assert!(seen.insert((keys, scope)), "{keys}");
            }
        }
    }

    #[test]
    fn every_mac_key_parses() {
        for keys in SHORTCUTS.iter().filter_map(|shortcut| shortcut.mac_keys) {
            for keystroke in keys.split(' ') {
                assert!(Keystroke::parse(keystroke).is_ok(), "{keys}");
            }
        }
    }

    #[gpui_kit::test]
    fn teams_message_presence_and_call_keys_resolve(cx: &mut TestAppContext) {
        registered(cx);
        let typing = ["AppShell", "Composer", "Input"];
        for (keys, label) in [
            ("ctrl-r", "Go to compose box"),
            ("alt-shift-r", "Reply to the last message"),
            ("ctrl-up", "Edit last message"),
            ("ctrl-alt-up", "Go to previous unread conversation"),
            ("ctrl-alt-down", "Go to next unread conversation"),
            ("ctrl-g", "Go to a specific chat or channel"),
            ("alt-shift-q", "Set presence status to Available"),
            ("alt-shift-y", "Set presence status to Busy"),
            ("alt-shift-u", "Set presence status to Do Not Disturb"),
            ("alt-shift-k", "Set presence status to Be Right Back"),
            ("alt-shift-w", "Set presence status to Away"),
            ("ctrl-shift-a", "Accept video call"),
            ("ctrl-shift-s", "Accept audio call"),
            ("ctrl-shift-p", "Toggle background blur"),
            ("alt-shift-c", "Toggle live captions"),
        ] {
            assert_eq!(
                bound_action(cx, keys, &typing),
                Some(action_for(label)),
                "{keys}"
            );
        }
    }

    #[test]
    fn every_group_lists_shortcuts_and_keys_read_like_teams() {
        for group in Group::ALL {
            assert!(shortcuts_in(group).next().is_some(), "{group:?}");
        }
        assert_eq!(display_keys("ctrl-shift-a"), "Ctrl+Shift+A");
        assert_eq!(display_keys("alt-up"), "Alt+Up");
        assert_eq!(display_keys("ctrl-."), "Ctrl+.");
        assert_eq!(display_keys("ctrl-space"), "Ctrl+Space");
        assert_eq!(display_keys("alt-shift-="), "Alt+Shift+Plus");
        assert_eq!(display_keys("alt-shift--"), "Alt+Shift+Minus");
        assert_eq!(display_keys("alt-shift-0"), "Alt+Shift+0");
        assert_eq!(display_keys("ctrl-alt--"), "Ctrl+Alt+Minus");
        assert_eq!(display_keys("pageup"), "Page Up");
        assert_eq!(display_keys("pagedown"), "Page Down");
        assert_eq!(display_keys("home"), "Home");
        assert_eq!(display_keys("end"), "End");
    }

    #[gpui_kit::test]
    fn page_keys_scroll_messages_but_stay_with_text_fields(cx: &mut TestAppContext) {
        registered(cx);
        cx.update(crate::views::composer::bind_keys);
        for (keys, scroll, edit) in [
            ("pageup", "ScrollMessagesPageUp", "MovePageUp"),
            ("pagedown", "ScrollMessagesPageDown", "MovePageDown"),
            ("home", "ScrollMessagesToTop", "MoveHome"),
            ("end", "ScrollMessagesToBottom", "MoveEnd"),
        ] {
            for contexts in [&["AppShell"][..], &["AppShell", "Composer", "Input"][..]] {
                let bound = bound_action(cx, keys, contexts).unwrap();
                assert!(bound.ends_with(scroll), "{keys} in {contexts:?}: {bound}");
            }
            let other_field = bound_action(cx, keys, &["AppShell", "Input"]).unwrap();
            assert!(other_field.ends_with(edit), "{keys}: {other_field}");
        }
    }

    #[gpui_kit::test]
    fn ctrl_tab_switches_chats_also_while_typing(cx: &mut TestAppContext) {
        registered(cx);
        for contexts in [&["AppShell"][..], &["AppShell", "Composer", "Input"][..]] {
            assert_eq!(
                bound_action(cx, "ctrl-tab", contexts),
                Some(action_for("Next chat or channel")),
                "{contexts:?}"
            );
            assert_eq!(
                bound_action(cx, "ctrl-shift-tab", contexts),
                Some(action_for("Previous chat or channel")),
                "{contexts:?}"
            );
        }
    }

    #[gpui_kit::test]
    fn zoom_keys_match_teams_and_leave_the_composer_subscript_alone(cx: &mut TestAppContext) {
        registered(cx);
        for (keys, label) in [
            ("ctrl-=", "Zoom in"),
            ("ctrl-+", "Zoom in"),
            ("ctrl-shift-=", "Zoom in"),
            ("ctrl--", "Zoom out"),
            ("ctrl-_", "Zoom out"),
            ("ctrl-0", "Reset zoom level"),
        ] {
            assert_eq!(
                bound_action(cx, keys, &["AppShell"]),
                Some(action_for(label)),
                "{keys}"
            );
        }
        let typing = ["AppShell", "Composer", "Input"];
        assert_eq!(
            bound_action(cx, "ctrl-=", &typing),
            Some(action_for("Subscript"))
        );
        assert_eq!(
            bound_action(cx, "ctrl--", &typing),
            Some(action_for("Zoom out"))
        );
        assert_eq!(display_keys("ctrl-="), "Ctrl+Plus");
    }

    #[gpui_kit::test]
    fn composer_format_and_table_keys_match_teams(cx: &mut TestAppContext) {
        registered(cx);
        let typing = ["AppShell", "Composer", "Input"];
        for (keys, label) in [
            ("ctrl-shift-x", "Expand compose box"),
            ("ctrl-enter", "Send (expanded compose box)"),
            ("ctrl-alt-x", "Strikethrough"),
            ("ctrl-alt-=", "Insert column or row"),
            ("ctrl-alt-+", "Insert column or row"),
            ("ctrl-alt--", "Delete column, row, or table"),
            ("ctrl-shift-b", "Code block"),
            ("ctrl-alt-4", "Quote"),
            ("ctrl-alt-1", "Heading 1"),
            ("ctrl-alt-3", "Heading 3"),
            ("ctrl-alt-p", "Paragraph"),
        ] {
            assert_eq!(
                bound_action(cx, keys, &typing),
                Some(action_for(label)),
                "{keys}"
            );
        }
    }
}
