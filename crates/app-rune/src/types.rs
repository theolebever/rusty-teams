//! Contract between the backend bridge (`bridge.rs`) and the Rune view (`ui.rs`).
//! Data snapshots only: no Rune or runtime handles.

/// One row of the chat list, newest activity first.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatRow {
    pub id: String,
    pub title: String,
    /// "Sender: text" of the last message, single line.
    pub preview: String,
    pub unread: bool,
    /// Local time, "14:05" today, "08/11" otherwise. Empty when unknown.
    pub when: String,
}

/// A team and its visible channels in sidebar order.
#[derive(Debug, Clone, PartialEq)]
pub struct TeamRow {
    pub id: String,
    pub name: String,
    pub channels: Vec<ChannelRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRow {
    pub hidden: bool,
    pub id: String,
    pub name: String,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TeamDetails {
    pub hidden: bool,
    pub rights: store::TeamRights,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChannelDetails {
    pub private: bool,
    pub mentions: store::ChannelMentions,
    pub notifications: store::ChannelNotifications,
}

/// One message of the open conversation, oldest first.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageRow {
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub sender_id: Option<String>,
    pub system: bool,
    pub id: String,
    pub reply_to_id: Option<String>,
    pub deleted: bool,
    pub can_delete: bool,
    pub forwarded: bool,
    pub importance: store::MessageImportance,
    pub reactions: Vec<teams_core::ReactionSummary>,
    pub sender: String,
    /// Local time, "14:05" today, "08/11 14:05" otherwise.
    pub when: String,
    /// Body as plain text (HTML stripped, entities decoded, paragraphs as newlines).
    pub text: String,
    pub mine: bool,
    pub media: crate::media::Content,
}

/// The pinned message of a conversation, shown in the bar under its header.
#[derive(Debug, Clone, PartialEq)]
pub struct PinnedRow {
    pub message_id: String,
    pub conversation_id: String,
    pub sender: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChatDetails {
    pub importance: store::MessageImportance,
    pub desktop_notifications: teams_core::DesktopNotifications,
    pub avatar_id: Option<String>,
    /// Up to two other people of a group chat, drawn as a pair when it has no picture of its own.
    pub group: Vec<store::MemberRecord>,
    pub members: Vec<store::MemberRecord>,
    /// The kind the store records: "oneOnOne", "group" or "meeting". Empty in most tests.
    pub kind: String,
    pub muted: bool,
    pub presence: Option<teams_core::Presence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SendTarget {
    pub conversation_id: String,
    pub thread_root_id: Option<String>,
    pub channel: bool,
}

/// A directory search hit, for the new-chat and add-people panels.
#[derive(Debug, Clone, PartialEq)]
pub struct Person {
    pub user_id: String,
    pub name: String,
    pub mail: Option<String>,
}

/// The original message referenced by a chat reply.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplyReference {
    pub message_id: String,
    pub sender: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Composed {
    pub inline: Vec<(String, state::outgoing::InlineImage)>,
    pub importance: store::MessageImportance,
    pub subject: Option<String>,
    pub banner: Option<teams_core::AnnouncementBanner>,
    pub text: String,
    pub mentions: Vec<teams_core::MentionInput>,
    pub gifs: Vec<chatsvc::Gif>,
    pub reply: Option<ReplyReference>,
}

/// What the bridge reports to the view. The view applies them in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    /// Answer to `check_app_update`: the release tag staged and ready to install, if any.
    ReleaseCheck(Result<Option<String>, String>),
    PopOutChat(String),
    MeetingCreated {
        request: u64,
        result: Result<(), String>,
    },
    InlineFile {
        target: SendTarget,
        marker: String,
        name: String,
        result: Result<Vec<u8>, String>,
    },
    ImageCopied(Result<Vec<u8>, String>),
    Video {
        url: String,
        result: Result<crate::video::Source, String>,
    },
    LibraryRoot {
        channel: String,
        result: Result<teams_core::DriveEntry, String>,
    },
    LibraryRows {
        channel: String,
        folder: teams_core::DriveFolder,
        result: Result<Vec<teams_core::DriveEntry>, String>,
    },
    Translated {
        conversation: String,
        message: String,
        source: String,
        language: String,
        result: Result<String, String>,
    },
    LanguageStamps {
        conversation: String,
        result: Result<Vec<teams_core::MessageLanguage>, String>,
    },
    PostFollowed {
        conversation: String,
        root: String,
        followed: bool,
    },
    ReactionPeople {
        conversation: String,
        message: String,
        result: Result<Vec<teams_core::ReactionInfo>, String>,
    },
    CardAction {
        scope: crate::card_state::Scope,
        result: Result<teams_core::CardActionOutcome, String>,
    },
    Scheduled {
        target: SendTarget,
        text: String,
        result: Result<(), String>,
    },
    ScheduledList(Result<Vec<chatsvc::ScheduledDraft>, String>),
    FollowedPresence(Vec<state::presence_follow::FollowedPerson>),
    OpenDirect(String),
    NotificationReply(String),
    NotificationRead(String),
    ChannelDescription {
        id: String,
        result: Result<String, String>,
    },
    ChannelChanged {
        id: String,
        deleted: bool,
        result: Result<(), String>,
    },
    ScheduledChanged {
        id: String,
        result: Result<Option<chatsvc::ScheduledDraft>, String>,
    },
    ComposeFailed {
        target: SendTarget,
        composed: Composed,
        files: Vec<teams_core::FileReference>,
        error: String,
    },
    Outbox(Vec<crate::outbox::Row>),
    NotificationPause(Option<chrono::DateTime<chrono::Utc>>),
    MeetingReady(Result<String, String>),
    CalendarRange {
        start: chrono::NaiveDate,
        end: chrono::NaiveDate,
        rows: Vec<crate::screens::CalendarRow>,
    },
    SwitcherSearch {
        session: String,
        query: String,
        result: Result<teams_core::substrate_search::Suggestions, String>,
    },
    TeamMetadata {
        teams: std::collections::HashMap<String, TeamDetails>,
        channels: std::collections::HashMap<String, ChannelDetails>,
        pinned: Vec<String>,
    },
    CopyLink(Result<String, String>),
    Folders(Vec<teams_core::ChatFolder>),
    ChatPaging {
        more: bool,
        loading: bool,
    },
    Saved(Result<Vec<teams_core::SavedMessage>, String>),
    /// Directory search answer for `query` (`new_chat.rs`).
    People {
        query: String,
        rows: Vec<Person>,
    },
    /// A chat made by `create_chat`; the view opens it.
    ChatCreated(String),
    ChatCreateFailed(String),
    Audio {
        url: String,
        result: Result<Vec<u8>, String>,
    },
    CallHistory(Result<Vec<chatsvc::CallLogEntry>, String>),
    /// Local and account settings for the settings panes, notifications and tray.
    Preferences(Box<crate::settings::Preferences>),
    /// A message @mentioning the user arrived in a chat that was not in front (tray dot).
    Mentioned(String),
    AgentSettings(agents::AgentSettings),
    AgentResult(String),
    /// A tool step of the running agent.
    AgentProgress(String),
    /// The GPUI client's stored agent runs (`agent_panel::stored_runs`).
    AgentRuns(Vec<crate::agent_panel::Run>),
    /// Whether the organization's messaging policy allows Urgent messages.
    PriorityPolicy(bool),
    Details(std::collections::HashMap<String, ChatDetails>),
    Pinned {
        conversation_id: String,
        pins: Vec<PinnedRow>,
    },
    /// Ids of the edited messages of the open conversation (`message_menu.rs`).
    Edited {
        conversation_id: String,
        ids: Vec<String>,
    },
    Typing(chatsvc::TypingEvent),
    Receipts {
        conversation_id: String,
        states: std::collections::HashMap<String, teams_core::ReceiptState>,
    },
    FirstUnread {
        conversation_id: String,
        message_id: Option<String>,
    },
    Live(app_backend::backend::LiveState),
    LiveRetryReady,
    Synced(chrono::DateTime<chrono::Utc>),
    Deleted {
        conversation_id: String,
        message_id: String,
    },
    Restored {
        conversation_id: String,
        message_id: String,
    },
    Forwarded {
        conversation_id: String,
        message_id: String,
        result: Result<(), String>,
    },
    EditFinished {
        conversation_id: String,
        message_id: String,
        result: Result<(), String>,
    },
    /// Human-readable connection line: "Connecting…", "Online", "Sign in in the browser window", …
    Status(String),
    /// The Teams session ended and needs a sign-in again (`account_picker.rs`).
    SessionExpired,
    /// The sign-in window of an account could not open; the picker offers the choice again.
    SignInFailed(String),
    /// The signed-in user, known once the first sidebar refresh stored it.
    Me {
        user_id: String,
        name: String,
        email: String,
    },
    OwnStatus(teams_core::PresenceStatus),
    Profile {
        user_id: String,
        result: Result<teams_core::PersonProfile, String>,
    },
    /// A 1:1 chat found or created for a person; the view selects it.
    OpenChat(String),
    /// Opens a chat and jumps to the message that was clicked in a notification.
    OpenMessage {
        conversation_id: String,
        message_id: String,
    },
    /// Full chat list, replaces the previous one.
    Chats(Vec<ChatRow>),
    Teams(Vec<TeamRow>),
    Appearance(app_backend::appearance::AppearanceSettings),
    Activity(teams_core::ActivitySnapshot),
    Call(calling::CallUpdate),
    /// How the next call starts; sent before its first `Call` update.
    CallIntro(crate::calls::CallIntro),
    /// The org recording policy and our own tenant, read when a call starts.
    RecordingRights {
        policy: Option<chatsvc::RecordingPolicy>,
        own_tenant: Option<String>,
    },
    Ring(calling::EngineEvent),
    VideoReady,
    Image {
        key: String,
        bytes: Vec<u8>,
    },
    ImagePreview {
        key: String,
        bytes: Vec<u8>,
        preview: Option<crate::media::Preview>,
    },
    ImageFailed {
        key: String,
        error: String,
    },
    Attachment {
        target: SendTarget,
        path: std::path::PathBuf,
        result: Result<teams_core::UploadedFile, String>,
    },
    Calendar {
        week: chrono::NaiveDate,
        rows: Vec<crate::screens::CalendarRow>,
    },
    CalendarRefresh,
    /// Calendar events of the agenda window (next seven days), raw from the backend.
    Agenda(Vec<chatsvc::CalendarEvent>),
    /// The chat list section settings; the adaptive rail adds channel mentions to the badge.
    SectionSettings(teams_core::ChatSectionSettings),
    /// Answer to `load_reminders`: the Outlook reminders of that range.
    LiveMeeting {
        thread_id: String,
        meeting: Option<calling::meeting::LiveMeeting>,
    },
    OutlookReminders {
        start: chrono::DateTime<chrono::Utc>,
        end: chrono::DateTime<chrono::Utc>,
        result: Result<Vec<chatsvc::Reminder>, String>,
    },
    Search {
        conversation_id: String,
        query: String,
        rows: Vec<MessageRow>,
    },
    /// Answer to the chat-list search box (`search.rs`).
    GlobalSearch(crate::search::Results),
    /// Full message list of one conversation, replaces the previous one for that id.
    Messages {
        conversation_id: String,
        rows: Vec<MessageRow>,
    },
    /// Answer to `search_gifs`; empty query means trending.
    Gifs {
        query: String,
        result: Result<Vec<chatsvc::Gif>, String>,
    },
    /// Answer to `list_cloud_files` for that place.
    CloudFiles {
        place: crate::cloud_picker::Place,
        result: Result<Vec<teams_core::DriveEntry>, String>,
    },
    /// Answer to `attach_cloud_file`: the reference the draft sends, by file name.
    CloudAttached {
        target: SendTarget,
        name: String,
        result: Result<teams_core::FileReference, String>,
    },
    /// Sending could not be confirmed; retain the text for the originating conversation.
    SendFailed {
        target: SendTarget,
        text: String,
        reply: Option<ReplyReference>,
        files: Vec<teams_core::FileReference>,
        error: String,
    },
}

/// What the view asks of the bridge. Calls return at once; results arrive as `Update`s.
pub trait Actions {
    /// Backend events since the last call, for the hosted `AppState` (`app_host.rs`).
    fn backend_events(&mut self) -> Vec<app_backend::backend::BackendEvent> {
        Vec::new()
    }
    /// The store the hosted `AppState` reads; `None` where nothing is hosted (tests).
    fn store(&self) -> Option<std::sync::Arc<store::Store>> {
        None
    }
    /// Outbox rows Rune sends itself, which the hosted `AppState` leaves alone.
    fn claimed_outbox(
        &self,
    ) -> Option<std::sync::Arc<std::sync::Mutex<std::collections::HashSet<String>>>> {
        None
    }
    /// The registered accounts (`accounts.rs`), for the account picker.
    fn accounts(&self) -> Vec<crate::accounts::Account> {
        Vec::new()
    }
    /// The account folder this run uses.
    fn current_folder(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// Opens the sign-in window of the current account.
    fn sign_in(&self) {}
    /// Makes `folder` the account to start with and restarts on it; the caller quits on `Ok`.
    fn switch_account(&self, _folder: &std::path::Path) -> Result<(), String> {
        Err("Not available in this mode".into())
    }
    /// Adds an account in a new folder and restarts on it; the caller quits on `Ok`.
    fn add_account(&self) -> Result<(), String> {
        Err("Not available in this mode".into())
    }
    fn pop_out_chat(&self, _id: &str) {}
    fn create_meeting(&self, _request: u64, _draft: app_backend::schedule::MeetingDraft) {}
    fn load_inline_file(&self, _target: SendTarget, _marker: String, _path: std::path::PathBuf) {}
    fn export_image(
        &self,
        _bytes: Vec<u8>,
        _rotation: u8,
        _destination: Option<std::path::PathBuf>,
    ) {
    }
    fn load_video(&self, _url: &str) {}
    fn library_root(&self, _channel: &str) {}
    fn library_rows(&self, _channel: &str, _folder: teams_core::DriveFolder) {}
    fn translate_message(
        &self,
        _conversation: &str,
        _message: &str,
        _source: String,
        _language: String,
    ) {
    }
    fn load_language_stamps(&self, _conversation: &str) {}
    fn load_post_followed(&self, _conversation: &str, _root: &str) {}
    fn set_post_followed(&self, _conversation: &str, _root: &str, _followed: bool) {}
    fn load_reaction_people(&self, _conversation: &str, _message: &str) {}
    fn card_action(&self, _scope: crate::card_state::Scope, _action: teams_core::CardAction) {}
    fn refresh_card(
        &self,
        _scope: crate::card_state::Scope,
        _action: teams_core::ExecuteAction,
        _trigger: teams_core::ExecuteTrigger,
    ) {
    }
    fn schedule_message(
        &self,
        _target: SendTarget,
        _text: String,
        _at: chrono::DateTime<chrono::Utc>,
    ) {
    }
    fn load_scheduled(&self) {}
    fn save_composition(
        &self,
        id: &str,
        composed: &Composed,
        _files: &[teams_core::FileReference],
    ) -> Result<(), String> {
        self.save_draft(id, &composed.text);
        Ok(())
    }
    fn load_composition(&self, id: &str) -> Option<(Composed, Vec<teams_core::FileReference>)> {
        Some((
            Composed {
                text: self.load_draft(id)?,
                ..Default::default()
            },
            vec![],
        ))
    }
    fn follow_presence(&self, _user_id: &str, _name: &str, _follow: bool) {}
    fn load_channel_description(&self, _id: &str) {}
    fn change_channel(&self, _id: &str, _edit: Option<(String, String)>) {}
    fn change_scheduled(&self, _draft: chatsvc::ScheduledDraft, _text: Option<String>) {}
    fn retry_outbox(&self, _id: &str) {}
    /// Looks for a newer release and stages it; answered with `Update::ReleaseCheck`.
    fn check_app_update(&self) {}
    fn save_message(&self, _conversation: &str, _message: &str, _root: Option<String>) {}
    fn copy_message_link(&self, _conversation: &str, _message: &str) {}
    fn set_notification_pause(&self, _until: Option<chrono::DateTime<chrono::Utc>>) {}
    fn set_work_location(
        &self,
        _location: Option<(teams_core::WorkLocationKind, chrono::DateTime<chrono::Utc>)>,
    ) {
    }
    /// Places the Echo test call (the settings menu's "Make a test call").
    fn start_test_call(&self) {}
    fn search_switcher(
        &self,
        _session: teams_core::substrate_search::SearchSession,
        _query: String,
    ) {
    }
    fn set_channel_pinned(&self, _id: &str, _pinned: bool) {}
    fn set_channel_shown(&self, _id: &str, _shown: bool) {}
    fn set_team_shown(&self, _id: &str, _shown: bool) {}
    fn set_channel_notifications(&self, _id: &str, _notifications: store::ChannelNotifications) {}
    fn copy_team_link(&self, _id: &str, _channel: bool) {}
    fn create_channel(&self, _team: &str, _name: &str, _description: &str, _private: bool) {}
    fn change_folders(&self, _change: teams_core::FolderChange) {}
    fn move_to_folder(&self, _id: &str, _folder: &str) {}
    fn remove_from_folder(&self, _id: &str, _folder: &str) {}
    fn set_folder_expanded(&self, _id: &str, _expanded: bool) {}
    fn load_older_chats(&self) {}
    fn set_chat_notifications(
        &self,
        _id: &str,
        _mode: teams_core::ChatNotificationMode,
        _desktop: teams_core::DesktopNotifications,
    ) {
    }
    fn remove_chat_history(&self, _id: &str) {}
    fn load_saved(&self) {}
    fn unsave(&self, _item: &teams_core::SavedMessage) {}
    fn set_chat_muted(&self, _id: &str, _muted: bool) {}
    /// `read == false` marks the chat unread.
    fn set_chat_read(&self, _id: &str, _read: bool) {}
    fn hide_chat(&self, _id: &str) {}
    fn leave_chat(&self, _id: &str) {}
    fn search_people(&self, _query: &str) {}
    /// One id makes a 1:1, several a group; the answer is `Update::ChatCreated`.
    fn create_chat(&self, _user_ids: Vec<String>, _topic: Option<String>, _first_message: String) {}
    fn add_members(&self, _id: &str, _people: Vec<store::MemberRecord>) {}
    fn remove_member(&self, _id: &str, _user_id: &str) {}
    fn load_audio(&self, _url: &str) {}
    fn call_back(&self, _entry: &chatsvc::CallLogEntry) {}
    fn load_call_history(&self) {}
    /// Runs agent `id` on `prompt` in `working_dir` (`~` when empty); progress arrives as
    /// `Update::AgentProgress`, the end as `Update::AgentResult`.
    fn run_agent(&self, _id: &str, _prompt: &str, _working_dir: &str) {}
    fn run_agent_action(&self, _id: &str, _prompt: &str, _working_dir: &str, _session: &str) {}
    fn stop_agent(&self) {}
    /// Saves the agents settings where GPUI keeps them (`agents::SETTINGS_KEY`).
    fn save_agent_settings(&self, _settings: agents::AgentSettings) {}
    fn rename_chat(&self, _id: &str, _title: &str) {}
    fn meet_now(&self, _conversation_id: &str) {}
    /// Rings a chat's members, with video or audio only (GPUI's `start_chat_call`).
    fn start_chat_call(&self, _conversation_id: &str, _video: bool) {}
    /// Shows the cached messages at once, then fetches newer ones.
    fn open(&self, conversation_id: &str);
    fn open_at(&self, conversation_id: &str, _message: Option<&str>) {
        self.open(conversation_id);
    }
    fn send(&self, target: SendTarget, text: String, files: Vec<teams_core::FileReference>);
    fn send_typing(&self, _target: SendTarget, _active: bool) {}
    fn load_older(&self, _conversation_id: &str) {}
    fn open_thread(&self, _conversation_id: &str, _root: &str) {}
    fn search(&self, _conversation_id: &str, _query: &str) {}
    /// Chats matching the query and messages across all cached conversations.
    fn search_all(&self, _query: &str) {}
    fn react(&self, _conversation_id: &str, _message_id: &str, _reaction: &str, _remove: bool) {}
    fn delete_message(&self, _conversation_id: &str, _message_id: &str) {}
    fn undo_delete_message(&self, _conversation_id: &str, _message_id: &str) {}
    fn retry_live(&self) {}
    fn read_only(&self) -> bool {
        false
    }
    /// Edits the HTML body, retaining stored mention identities.
    fn edit_message(&self, _conversation_id: &str, _message_id: &str, _html: &str) {}
    fn pin_message(&self, _conversation_id: &str, _message_id: &str, _pin: bool) {}
    fn forward_message(
        &self,
        _source_id: &str,
        _target_id: &str,
        _message_ids: &[String],
        _comment: &str,
    ) {
    }
    fn mark_unread_from(&self, _conversation_id: &str, _message_id: &str) {}
    fn set_appearance(&self, _settings: app_backend::appearance::AppearanceSettings) {}
    /// Saves one settings edit where GPUI keeps it; a failure republishes `Update::Preferences`.
    fn save_setting(&self, _change: crate::settings::Change) {}
    /// Snoozes the Outlook reminder of a meeting until a time, or dismisses it (`None`).
    fn write_reminder(
        &self,
        _event_id: &str,
        _snooze_until: Option<chrono::DateTime<chrono::Utc>>,
    ) {
    }
    /// Reads the Outlook reminders between two times, answered with `Update::OutlookReminders`.
    fn load_reminders(
        &self,
        _start: chrono::DateTime<chrono::Utc>,
        _end: chrono::DateTime<chrono::Utc>,
    ) {
    }
    /// Looks up whether a meeting runs in a thread, answered with `Update::LiveMeeting`.
    fn load_live_meeting(&self, _thread_id: &str) {}
    /// Lists audio devices and cameras, answered with `Update::Call(Devices | Cameras)`.
    fn load_devices(&self) {}
    fn load_calendar(&self, _week: chrono::NaiveDate) {}
    fn load_calendar_range(&self, start: chrono::NaiveDate, _end: chrono::NaiveDate) {
        self.load_calendar(start);
    }
    fn respond_event(
        &self,
        _id: &str,
        _ical_uid: Option<&str>,
        _reply: chatsvc::Reply,
        _send_response: bool,
    ) {
    }
    fn mark_activity_read(&self, _id: &str) {}
    fn mark_all_activity_read(&self) {}
    fn join_call(&self, _url: &str, _video: bool) {}
    /// Whether the call launcher exists, so `join_call` can work.
    fn calling_ready(&self) -> bool {
        true
    }
    fn call_command(&self, _command: calling::CallCommand) {}
    fn take_video(&self) -> Vec<(calling::VideoKey, std::sync::Arc<calling::VideoPicture>)> {
        Vec::new()
    }
    fn accept_call(&self, _ring_id: u64, _video: bool) {}
    fn decline_call(&self, _ring_id: u64) {}
    fn load_image(&self, _image: teams_core::ImageRef) {}
    /// Fetch photos of call participants so camera-off tiles can draw them.
    fn warm_avatars(&self, _user_ids: Vec<String>) {}
    fn download_file(&self, _url: String, _path: std::path::PathBuf) {}
    fn upload_file(&self, _target: SendTarget, _path: std::path::PathBuf) {}
    fn discard_attachment(&self, _uploaded: teams_core::UploadedFile) {}
    fn set_availability(&self, _forced: Option<teams_core::ForcedAvailability>) {}
    fn set_status_note(&self, _note: Option<teams_core::StatusNote>) {}
    fn load_profile(&self, _user_id: &str) {}
    /// Finds or creates the 1:1 chat with a person; answered with `Update::OpenChat`.
    fn open_direct(&self, _user_id: &str) {}
    fn call_person(&self, _user_id: &str, _name: &str) {}
    /// `send` with mentions and GIFs; fakes that only know `send` still get the text.
    fn send_composed(
        &self,
        target: SendTarget,
        composed: Composed,
        files: Vec<teams_core::FileReference>,
    ) {
        self.send(target, composed.text, files);
    }
    /// Answered with `Update::Gifs`.
    fn search_gifs(&self, _query: &str) {}
    /// Answered with `Update::CloudFiles`.
    fn list_cloud_files(&self, _place: crate::cloud_picker::Place) {}
    /// Shares a OneDrive file with the conversation; answered with `Update::CloudAttached`.
    fn attach_cloud_file(&self, _target: SendTarget, _file: teams_core::CloudFile) {}
    /// Stores the unsent text of a conversation; blank text deletes the draft.
    fn save_draft(&self, _conversation_id: &str, _text: &str) {}
    fn load_draft(&self, _conversation_id: &str) -> Option<String> {
        None
    }
}
