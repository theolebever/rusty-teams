//! The settings dialog.

#[cfg(target_os = "linux")]
pub mod linux_install;
#[cfg(target_os = "linux")]
pub mod linux_update;
pub mod quit_confirm;
pub mod reopen_view;
pub mod settings;
pub mod views;

pub use app_agents::agents;
pub use app_notify::notify;
#[cfg(target_os = "linux")]
use app_widgets::main_window;
use app_widgets::{active_appearance, active_locale, i18n, window_corners};
pub use state::*;
