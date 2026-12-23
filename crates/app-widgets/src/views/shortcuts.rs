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

pub use state::shortcut_table::{
    Command, Group, PUSH_TO_TALK_LABEL, SHORTCUTS, Scope, Shortcut, display_keys,
    english_display_keys, keys_for_label, label_text, shortcuts_in,
};

/// Push to talk lasts while Ctrl, or Option on a Mac, is held with Space.
pub fn push_to_talk_modifier_held(modifiers: &Modifiers) -> bool {
    modifiers.control || (cfg!(target_os = "macos") && modifiers.alt)
}

/// The GPUI action a shortcut runs.
pub fn action(command: Command) -> Box<dyn Action> {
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
