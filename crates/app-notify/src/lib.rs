//! Notifications: the center that decides, and the toasts and call cards it draws.

pub mod notify;
pub mod views;

use app_widgets::{active_appearance, active_locale, activity_center, i18n, main_window};
pub use state::*;
