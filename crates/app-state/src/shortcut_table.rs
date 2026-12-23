//! The keyboard shortcut table both UIs bind and list in their shortcuts dialog. Keys are written
//! as GPUI keystrokes (`ctrl-shift-a`); each UI maps a [`Command`] to its own action.

use app_base::ui_locale::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    General,
    Navigation,
    Composer,
    Calls,
}

impl Group {
    pub const ALL: [Group; 4] = [
        Group::General,
        Group::Navigation,
        Group::Composer,
        Group::Calls,
    ];

    pub fn title(self) -> String {
        match self {
            Group::General => tr("shortcuts.group.general"),
            Group::Navigation => tr("shortcuts.group.navigation"),
            Group::Composer => tr("shortcuts.group.composer"),
            Group::Calls => tr("shortcuts.group.calls"),
        }
    }
}

/// Where a shortcut fires: everywhere, or only outside the composer or text fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Global,
    OutsideComposer,
    GlobalOverTextFields,
    OutsideTextFields,
    Composer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    OpenSwitcher,
    NewChat,
    PopOutSelectedChat,
    ShowShortcuts,
    OpenSettings,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    SetPresenceAvailable,
    SetPresenceBusy,
    SetPresenceDoNotDisturb,
    SetPresenceBeRightBack,
    SetPresenceAway,
    OpenActivity,
    OpenChatsTab,
    OpenChannelsTab,
    OpenCalendar,
    OpenSaved,
    OpenCallsTab,
    OpenAgents,
    PreviousConversation,
    NextConversation,
    PreviousUnreadConversation,
    NextUnreadConversation,
    GoToComposeBox,
    OpenChatFilter,
    ScrollMessagesPageUp,
    ScrollMessagesPageDown,
    ScrollMessagesToTop,
    ScrollMessagesToBottom,
    FilterUnreadChats,
    FilterNonMeetingChats,
    FilterMeetingChats,
    FilterMutedChats,
    ClearChatFilters,
    FindInChat,
    ReplyToHovered,
    ReplyToLastMessage,
    EditLastMessage,
    JumpToLastReadOrNewest,
    ToggleBold,
    ToggleItalic,
    ToggleUnderline,
    ToggleFormatBar,
    SendExpanded,
    ToggleStrike,
    ToggleSuperscript,
    ToggleSubscript,
    ToggleCode,
    EditLink,
    PastePlainText,
    ScheduleSend,
    InsertTableLine,
    RemoveTableLine,
    ToggleCodeBlock,
    ToggleQuote,
    SetHeading1,
    SetHeading2,
    SetHeading3,
    SetParagraph,
    AcceptCall,
    AcceptAudioCall,
    DeclineCall,
    JoinMeetingFromToast,
    HangUpCall,
    ToggleCallMute,
    ToggleCallCamera,
    ToggleCallShare,
    ToggleCallHand,
    ToggleBackgroundBlur,
    ToggleLiveCaptions,
    OpenLobbyList,
    StartAudioCall,
    StartVideoCall,
    ToggleCallFullscreen,
    ZoomShareIn,
    ZoomShareOut,
    ZoomShareReset,
    PanShareUp,
    PanShareDown,
    PanShareLeft,
    PanShareRight,
    PushToTalk,
}

pub struct Shortcut {
    pub group: Group,
    /// English label; the lookup key for [`label_text`] and the alternate keys.
    pub label: &'static str,
    pub keys: &'static str,
    pub mac_keys: Option<&'static str>,
    pub scope: Scope,
    pub command: Command,
}

/// More keys for the shortcut with this label, bound but not listed.
pub const ALTERNATE_KEYS: &[(&str, &str)] = &[
    // Teams: Ctrl+E goes to search.
    ("Search and switch chats", "ctrl-e"),
    ("Previous chat or channel", "ctrl-shift-tab"),
    ("Next chat or channel", "ctrl-tab"),
    ("Zoom in on shared content", "alt-shift-+"),
    ("Insert column or row", "ctrl-alt-+"),
    ("Zoom in", "ctrl-+"),
    ("Zoom in", "ctrl-shift-="),
    ("Zoom in", "ctrl-shift-+"),
    ("Zoom out", "ctrl-_"),
    ("Zoom out", "ctrl-shift--"),
];

/// Linux folds Shift into the symbol (Alt+Shift+= arrives as Alt++), so these are bound there only.
const LINUX_SHIFTED_KEYS: &[(&str, &str)] = &[
    ("Zoom in on shared content", "alt-+"),
    ("Zoom out on shared content", "alt-_"),
    ("Reset zoom on shared content", "alt-)"),
];

pub const PUSH_TO_TALK_LABEL: &str = "Hold to talk while muted";

macro_rules! shortcut {
    ($group:ident, $scope:ident, $label:expr, $keys:expr, $mac_keys:expr, $command:ident) => {
        Shortcut {
            group: Group::$group,
            label: $label,
            keys: $keys,
            mac_keys: $mac_keys,
            scope: Scope::$scope,
            command: Command::$command,
        }
    };
}

// Ctrl+1 to Ctrl+6 open the rail items in their Teams order: Ctrl+4 is Calendar.
#[rustfmt::skip]
pub const SHORTCUTS: &[Shortcut] = &[
    shortcut!(General, OutsideComposer, "Search and switch chats", "ctrl-k", Some("cmd-k"), OpenSwitcher),
    shortcut!(General, Global, "New chat", "ctrl-n", Some("cmd-n"), NewChat),
    shortcut!(General, OutsideTextFields, "Pop out selected chat", "ctrl-enter", Some("cmd-enter"), PopOutSelectedChat),
    shortcut!(General, GlobalOverTextFields, "Keyboard shortcuts", "ctrl-.", Some("cmd-."), ShowShortcuts),
    shortcut!(General, GlobalOverTextFields, "Settings", "ctrl-,", Some("cmd-,"), OpenSettings),
    shortcut!(General, OutsideComposer, "Zoom in", "ctrl-=", Some("cmd-="), ZoomIn),
    shortcut!(General, GlobalOverTextFields, "Zoom out", "ctrl--", Some("cmd--"), ZoomOut),
    shortcut!(General, GlobalOverTextFields, "Reset zoom level", "ctrl-0", Some("cmd-0"), ZoomReset),
    shortcut!(General, Global, "Set presence status to Available", "alt-shift-q", None, SetPresenceAvailable),
    shortcut!(General, Global, "Set presence status to Busy", "alt-shift-y", None, SetPresenceBusy),
    shortcut!(General, Global, "Set presence status to Do Not Disturb", "alt-shift-u", None, SetPresenceDoNotDisturb),
    shortcut!(General, Global, "Set presence status to Be Right Back", "alt-shift-k", None, SetPresenceBeRightBack),
    shortcut!(General, Global, "Set presence status to Away", "alt-shift-w", None, SetPresenceAway),
    shortcut!(Navigation, GlobalOverTextFields, "Open Activity", "ctrl-1", Some("cmd-1"), OpenActivity),
    shortcut!(Navigation, GlobalOverTextFields, "Show Chats", "ctrl-2", Some("cmd-2"), OpenChatsTab),
    shortcut!(Navigation, GlobalOverTextFields, "Show Channels", "ctrl-3", Some("cmd-3"), OpenChannelsTab),
    shortcut!(Navigation, GlobalOverTextFields, "Open Calendar", "ctrl-4", Some("cmd-4"), OpenCalendar),
    shortcut!(Navigation, GlobalOverTextFields, "Open Saved", "ctrl-shift-4", Some("cmd-shift-4"), OpenSaved),
    shortcut!(Navigation, GlobalOverTextFields, "Show Calls", "ctrl-5", Some("cmd-5"), OpenCallsTab),
    shortcut!(Navigation, GlobalOverTextFields, "Open Agents", "ctrl-6", Some("cmd-6"), OpenAgents),
    shortcut!(Navigation, GlobalOverTextFields, "Previous chat or channel", "alt-up", None, PreviousConversation),
    shortcut!(Navigation, GlobalOverTextFields, "Next chat or channel", "alt-down", None, NextConversation),
    shortcut!(Navigation, GlobalOverTextFields, "Go to previous unread conversation", "ctrl-alt-up", None, PreviousUnreadConversation),
    shortcut!(Navigation, GlobalOverTextFields, "Go to next unread conversation", "ctrl-alt-down", None, NextUnreadConversation),
    shortcut!(Navigation, GlobalOverTextFields, "Go to a specific chat or channel", "ctrl-g", Some("cmd-g"), OpenSwitcher),
    shortcut!(Navigation, Global, "Go to compose box", "ctrl-r", Some("cmd-r"), GoToComposeBox),
    shortcut!(Navigation, GlobalOverTextFields, "Open filter", "ctrl-shift-f", Some("cmd-shift-f"), OpenChatFilter),
    shortcut!(Navigation, OutsideTextFields, "Scroll messages up one page", "pageup", None, ScrollMessagesPageUp),
    shortcut!(Navigation, OutsideTextFields, "Scroll messages down one page", "pagedown", None, ScrollMessagesPageDown),
    shortcut!(Navigation, OutsideTextFields, "Scroll messages to the top", "home", None, ScrollMessagesToTop),
    shortcut!(Navigation, OutsideTextFields, "Scroll messages to the bottom", "end", None, ScrollMessagesToBottom),
    shortcut!(Navigation, OutsideTextFields, "Filter chat list by unread chats only", "ctrl-alt-u", None, FilterUnreadChats),
    shortcut!(Navigation, OutsideTextFields, "Filter chat list by chats only", "ctrl-alt-c", None, FilterNonMeetingChats),
    shortcut!(Navigation, OutsideTextFields, "Filter chat list by meeting chats only", "ctrl-alt-b", None, FilterMeetingChats),
    shortcut!(Navigation, OutsideTextFields, "Filter chat list by muted chats only", "ctrl-alt-q", None, FilterMutedChats),
    shortcut!(Navigation, OutsideTextFields, "Remove all filters in the chat list", "ctrl-alt-z", None, ClearChatFilters),
    shortcut!(Composer, GlobalOverTextFields, "Find in chat", "ctrl-f", Some("cmd-f"), FindInChat),
    shortcut!(Composer, Global, "Reply to the message under the pointer", "alt-r", None, ReplyToHovered),
    shortcut!(Composer, Global, "Reply to the last message", "alt-shift-r", None, ReplyToLastMessage),
    shortcut!(Composer, Composer, "Edit last message", "ctrl-up", Some("cmd-up"), EditLastMessage),
    shortcut!(Composer, Global, "Jump to last read or newest message", "ctrl-j", Some("cmd-j"), JumpToLastReadOrNewest),
    shortcut!(Composer, Composer, "Bold", "ctrl-b", Some("cmd-b"), ToggleBold),
    shortcut!(Composer, Composer, "Italic", "ctrl-i", Some("cmd-i"), ToggleItalic),
    shortcut!(Composer, Composer, "Underline", "ctrl-u", Some("cmd-u"), ToggleUnderline),
    shortcut!(Composer, Composer, "Expand compose box", "ctrl-shift-x", Some("cmd-shift-x"), ToggleFormatBar),
    shortcut!(Composer, Composer, "Send (expanded compose box)", "ctrl-enter", Some("cmd-enter"), SendExpanded),
    shortcut!(Composer, Composer, "Strikethrough", "ctrl-alt-x", None, ToggleStrike),
    shortcut!(Composer, Composer, "Superscript", "ctrl-shift-=", None, ToggleSuperscript),
    shortcut!(Composer, Composer, "Subscript", "ctrl-=", None, ToggleSubscript),
    shortcut!(Composer, Composer, "Code", "ctrl-shift-c", None, ToggleCode),
    shortcut!(Composer, Composer, "Insert link", "ctrl-k", Some("cmd-k"), EditLink),
    shortcut!(Composer, Composer, "Paste as plain text", "ctrl-shift-v", Some("cmd-shift-v"), PastePlainText),
    shortcut!(Composer, Composer, "Schedule send", "ctrl-shift-enter", None, ScheduleSend),
    shortcut!(Composer, Composer, "Insert column or row", "ctrl-alt-=", None, InsertTableLine),
    shortcut!(Composer, Composer, "Delete column, row, or table", "ctrl-alt--", None, RemoveTableLine),
    shortcut!(Composer, Composer, "Code block", "ctrl-shift-b", None, ToggleCodeBlock),
    shortcut!(Composer, Composer, "Quote", "ctrl-alt-4", None, ToggleQuote),
    shortcut!(Composer, Composer, "Heading 1", "ctrl-alt-1", None, SetHeading1),
    shortcut!(Composer, Composer, "Heading 2", "ctrl-alt-2", None, SetHeading2),
    shortcut!(Composer, Composer, "Heading 3", "ctrl-alt-3", None, SetHeading3),
    shortcut!(Composer, Composer, "Paragraph", "ctrl-alt-p", None, SetParagraph),
    shortcut!(Calls, GlobalOverTextFields, "Accept video call", "ctrl-shift-a", Some("cmd-shift-a"), AcceptCall),
    shortcut!(Calls, GlobalOverTextFields, "Accept audio call", "ctrl-shift-s", Some("cmd-shift-s"), AcceptAudioCall),
    shortcut!(Calls, GlobalOverTextFields, "Decline call", "ctrl-shift-d", Some("cmd-shift-d"), DeclineCall),
    shortcut!(Calls, GlobalOverTextFields, "Join the meeting from its reminder", "ctrl-shift-j", Some("cmd-shift-j"), JoinMeetingFromToast),
    shortcut!(Calls, GlobalOverTextFields, "Hang up or leave", "ctrl-shift-h", Some("cmd-shift-h"), HangUpCall),
    shortcut!(Calls, GlobalOverTextFields, "Mute or unmute", "ctrl-shift-m", Some("cmd-shift-m"), ToggleCallMute),
    shortcut!(Calls, GlobalOverTextFields, "Turn camera on or off", "ctrl-shift-o", Some("cmd-shift-o"), ToggleCallCamera),
    shortcut!(Calls, GlobalOverTextFields, "Open the share menu or stop sharing", "ctrl-shift-e", Some("cmd-shift-e"), ToggleCallShare),
    shortcut!(Calls, GlobalOverTextFields, "Raise or lower hand", "ctrl-shift-k", Some("cmd-shift-k"), ToggleCallHand),
    shortcut!(Calls, GlobalOverTextFields, "Toggle background blur", "ctrl-shift-p", Some("cmd-shift-p"), ToggleBackgroundBlur),
    shortcut!(Calls, GlobalOverTextFields, "Toggle live captions", "alt-shift-c", None, ToggleLiveCaptions),
    shortcut!(Calls, GlobalOverTextFields, "Open the lobby list", "ctrl-shift-y", Some("cmd-shift-y"), OpenLobbyList),
    shortcut!(Calls, GlobalOverTextFields, "Start an audio call in this chat", "alt-shift-a", None, StartAudioCall),
    shortcut!(Calls, GlobalOverTextFields, "Start a video call in this chat", "alt-shift-v", None, StartVideoCall),
    shortcut!(Calls, GlobalOverTextFields, "Full screen", "f11", None, ToggleCallFullscreen),
    shortcut!(Calls, GlobalOverTextFields, "Zoom in on shared content", "alt-shift-=", Some("cmd-alt-="), ZoomShareIn),
    shortcut!(Calls, GlobalOverTextFields, "Zoom out on shared content", "alt-shift--", Some("cmd-alt--"), ZoomShareOut),
    shortcut!(Calls, GlobalOverTextFields, "Reset zoom on shared content", "alt-shift-0", Some("cmd-alt-0"), ZoomShareReset),
    shortcut!(Calls, OutsideTextFields, "Pan shared content up", "alt-shift-up", Some("cmd-alt-up"), PanShareUp),
    shortcut!(Calls, OutsideTextFields, "Pan shared content down", "alt-shift-down", Some("cmd-alt-down"), PanShareDown),
    shortcut!(Calls, OutsideTextFields, "Pan shared content left", "alt-shift-left", Some("cmd-alt-left"), PanShareLeft),
    shortcut!(Calls, OutsideTextFields, "Pan shared content right", "alt-shift-right", Some("cmd-alt-right"), PanShareRight),
    shortcut!(Calls, OutsideTextFields, PUSH_TO_TALK_LABEL, "ctrl-space", Some("alt-space"), PushToTalk),
];

impl Shortcut {
    pub fn keys_for_platform(&self) -> &'static str {
        match self.mac_keys {
            Some(mac_keys) if cfg!(target_os = "macos") => mac_keys,
            _ => self.keys,
        }
    }

    pub fn display_keys(&self) -> String {
        display_keys(self.keys_for_platform())
    }

    /// Every key this shortcut is bound to: its own, the alternates, then the macOS keys there.
    pub fn all_keys(&self) -> Vec<&'static str> {
        let mut keys = vec![self.keys];
        let linux_keys = LINUX_SHIFTED_KEYS
            .iter()
            .filter(|_| cfg!(target_os = "linux"));
        keys.extend(
            ALTERNATE_KEYS
                .iter()
                .chain(linux_keys)
                .filter(|(label, _)| *label == self.label)
                .map(|(_, alternate)| *alternate),
        );
        keys.extend(self.mac_keys.filter(|_| cfg!(target_os = "macos")));
        keys
    }

    /// The shortcuts dialog's search: `query` (lowercase, trimmed) in the label or the keys.
    pub fn matches_query(&self, query: &str) -> bool {
        let keys = normalize_keys(query);
        label_text(self.label).to_lowercase().contains(query)
            || normalize_keys(&self.display_keys()).contains(&keys)
            // English key names stay searchable in another UI language.
            || normalize_keys(&format_keys(self.keys_for_platform(), false)).contains(&keys)
    }
}

/// Display text for a shortcut label. The English label stays the lookup identifier.
pub fn label_text(label: &str) -> String {
    let slug = label
        .to_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    tr(&format!("shortcuts.label.{slug}"))
}

pub fn keys_for_label(label: &str) -> Option<String> {
    SHORTCUTS
        .iter()
        .find(|shortcut| shortcut.label == label)
        .map(Shortcut::display_keys)
}

pub fn display_keys(keys: &str) -> String {
    format_keys(keys, true)
}

/// Keep English key names searchable when a different UI language is selected.
pub fn english_display_keys(keys: &str) -> String {
    format_keys(keys, false)
}

fn format_keys(keys: &str, localized: bool) -> String {
    let (modifiers, key) = match keys.strip_suffix("--") {
        Some(modifiers) => (modifiers, "-"),
        None => keys.rsplit_once('-').unwrap_or(("", keys)),
    };
    modifiers
        .split('-')
        .filter(|part| !part.is_empty())
        .chain([key])
        .map(|part| {
            let (catalog_key, english) = match part {
                "ctrl" => return "Ctrl".to_owned(),
                "cmd" => return "Cmd".to_owned(),
                "alt" => return "Alt".to_owned(),
                "shift" => ("shortcuts.key.shift", "Shift"),
                "up" => ("shortcuts.key.up", "Up"),
                "down" => ("shortcuts.key.down", "Down"),
                "left" => ("shortcuts.key.left", "Left"),
                "right" => ("shortcuts.key.right", "Right"),
                "enter" => ("shortcuts.key.enter", "Enter"),
                "space" => ("shortcuts.key.space", "Space"),
                "pageup" => ("shortcuts.key.page_up", "Page Up"),
                "pagedown" => ("shortcuts.key.page_down", "Page Down"),
                "home" => ("shortcuts.key.home", "Home"),
                "end" => ("shortcuts.key.end", "End"),
                "=" => ("shortcuts.key.plus", "Plus"),
                "-" => ("shortcuts.key.minus", "Minus"),
                "escape" => ("shortcuts.key.escape", "Esc"),
                other => return other.to_uppercase(),
            };
            if localized {
                tr(catalog_key)
            } else {
                english.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn normalize_keys(keys: &str) -> String {
    keys.replace('⌘', "Cmd+")
        .replace('⇧', &format!("{}+", tr("shortcuts.key.shift")))
        .replace('⌥', "Alt+")
        .split_whitespace()
        .collect::<String>()
        .to_lowercase()
}

pub fn shortcuts_in(group: Group) -> impl Iterator<Item = &'static Shortcut> {
    SHORTCUTS
        .iter()
        .filter(move |shortcut| shortcut.group == group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rail_digits_follow_the_teams_order() {
        let command = |keys: &str| {
            SHORTCUTS
                .iter()
                .find(|shortcut| shortcut.keys == keys)
                .map(|shortcut| shortcut.command)
        };
        assert_eq!(command("ctrl-4"), Some(Command::OpenCalendar));
        assert_eq!(command("ctrl-shift-4"), Some(Command::OpenSaved));
        let search = SHORTCUTS
            .iter()
            .find(|shortcut| shortcut.label == "Search and switch chats")
            .expect("switcher shortcut");
        assert!(search.all_keys().contains(&"ctrl-e"));
    }

    #[test]
    fn keys_ignore_spacing_and_keep_punctuation() {
        assert_eq!(normalize_keys("Ctrl + Shift + K"), "ctrl+shift+k");
        assert_eq!(normalize_keys("⌘⇧K"), normalize_keys("Cmd+Shift+K"));
        assert_ne!(normalize_keys("Ctrl+."), normalize_keys("Ctrl+,"));
    }

    #[test]
    fn the_dialog_search_finds_labels_and_keys() {
        let _guard = app_backend::ui_locale::locale_test_lock();
        app_base::ui_locale::apply_locale("en");
        let find = SHORTCUTS
            .iter()
            .find(|shortcut| shortcut.label == "Find in chat")
            .expect("find shortcut");
        assert!(find.matches_query("find"));
        assert!(find.matches_query("ctrl+f"));
        assert!(!find.matches_query("camera"));
    }
}
