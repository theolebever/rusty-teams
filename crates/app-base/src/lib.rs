pub mod agent_api;
pub mod agents;
pub mod app_quit;
#[cfg(feature = "gpui")]
pub mod assets;
pub mod avatar_image;
pub mod blocks;
pub mod capabilities;
pub mod channel_files;
pub mod demo_cards;
pub mod demo_chart_cards;
pub mod demo_clip;
pub mod demo_gifs;
pub mod demo_input_cards;
pub mod demo_library;
pub mod demo_recap;
pub mod downloads;
pub mod emoji;
pub mod emoticons;
#[cfg(feature = "gpui")]
pub mod frame_log;
pub mod fuzzy;
#[cfg(feature = "gpui")]
pub mod image_clipboard;
pub mod image_view_math;
pub mod inline_image;
pub mod layout;
#[cfg(target_os = "linux")]
pub mod linux_desktop;
#[cfg(target_os = "linux")]
pub mod linux_fonts;
#[cfg(target_os = "linux")]
pub mod linux_gpu;
#[cfg(target_os = "linux")]
mod linux_idle;
#[cfg(target_os = "linux")]
pub mod linux_mic_mute;
pub mod native_dumps;
pub mod notify;
pub mod open_link;
pub mod read_state;
pub mod recap;
pub mod regional;
pub mod release_feed;
pub mod release_signature;
pub mod remote_image;
pub mod schedule_time;
pub mod single_instance;
pub mod start_flags;
pub mod status_choice;
pub mod stickers;
pub mod syntax;
pub mod system_font;
pub mod task_dialog;
#[cfg(feature = "gpui")]
pub mod theme;
pub mod translation;
pub mod ui_locale {
    pub use app_backend::ui_locale::*;

    pub fn apply_locale(locale: &str) {
        // `gpui_kit` shares the process-wide `rust_i18n` language: a locale-locked test leaves it alone.
        let global = app_backend::ui_locale::apply_locale(locale);
        #[cfg(feature = "gpui")]
        if global {
            gpui_kit::component::set_locale(locale);
        }
        #[cfg(not(feature = "gpui"))]
        let _ = global;
    }
}
pub mod updater;
pub mod user_activity;
pub mod window_focus;
pub use app_backend::{
    account_context, appearance, autostart, crash_log, diagnostics, format, orgs, presence_link,
    runtime, support, version,
};
#[cfg(feature = "gpui")]
pub mod zoom;
pub const APP_NAME: &str = "Rusty Teams";

/// The name the desktop shows for this instance: windows, tray, toasts, autostart.
pub fn app_name() -> std::borrow::Cow<'static, str> {
    match store::account::process().name() {
        Some(account) => format!("{APP_NAME} ({account})").into(),
        None => APP_NAME.into(),
    }
}
