pub mod account_context;
pub mod appearance;
pub mod autostart;
pub mod backend;
pub mod browser_sign_in;
pub mod crash_log;
pub mod custom;
pub mod diagnostics;
pub mod format;
pub mod google_calendar_sync;
pub mod google_oauth_client;
pub mod launcher;
pub mod live_backoff;
#[cfg(locales_from_disk)]
mod locale_catalogs;
pub mod notify;
mod omarchy;
pub mod org_watch;
pub mod orgs;
pub mod personal_sync;
pub mod presence_link;
pub mod renewal_wait;
pub mod runtime;
pub mod schedule;
pub mod schemes;
pub mod support;
pub mod ui_locale;
pub mod user_activity;
pub mod version;
pub mod watch;

#[cfg(not(locales_from_disk))]
rust_i18n::i18n!("locales", fallback = "en");
#[cfg(locales_from_disk)]
rust_i18n::i18n!(
    "no-embedded-locales",
    fallback = "en",
    backend = locale_catalogs::from_disk()
);
