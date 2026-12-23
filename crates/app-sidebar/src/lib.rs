//! The rail, the chat and channel list, the activity panel and the status menu.

pub mod views;

pub use app_agents::agents;
use app_agents_state::{activity_center, agent_api};
use app_base::{appearance, downloads, emoticons, format, theme, updater};
use app_widgets::{active_appearance, i18n, window_corners};
#[cfg(test)]
use state::demo;
use state::{
    activity, app_state, channel_filter, channel_menu, chat_actions, chat_filter, data,
    local_previews, notice, notify, own_status, people, reaction_model, rows, settings_section,
    sidebar_model,
};
