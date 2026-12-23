//! The connection banner under the title bar and the transient notice toast, as
//! `connection_banner.rs` and `notice_toast.rs` draw them in the GPUI app. The banner's kind,
//! words and timing come from `state::connection_banner`; status lines are notices.

use std::time::{Duration, Instant};

use app_backend::backend::{ConnectionState, LiveState};
use app_backend::schemes::active_palette;
use app_backend::ui_locale::tr;
use chrono::{DateTime, Local, Utc};
use rune::*;
use state::browser_sign_in::BrowserSignInState;
use state::connection_banner::{BannerKind, BannerTiming, banner_kind, banner_text};

use crate::avatar::rgb;
use crate::icons::sym;
use crate::types::Actions;
use crate::ui::{UiState, text, ts};

const NOTICE_FOR: Duration = Duration::from_secs(6);

#[derive(Default)]
pub struct State {
    /// The connection is not up: the window shows the reconnect page instead of its content.
    pub reconnecting: bool,
    connection: Option<ConnectionState>,
    live: Option<LiveState>,
    timing: BannerTiming,
    notice: Option<(String, Instant)>,
    seen: String,
    pub(crate) retry_ready: bool,
    pub(crate) last_sync: Option<DateTime<Utc>>,
    /// The Teams session ended while the window was up (`session_expired`).
    pub(crate) session_expired: bool,
}

impl State {
    /// What is wrong now, before `BannerTiming` delays it; Windows signs in inside the app.
    fn wanted(&self) -> Option<BannerKind> {
        let connection = self.connection.as_ref()?;
        banner_kind(
            connection,
            self.live.unwrap_or(LiveState::Off),
            &BrowserSignInState::Idle,
        )
    }

    pub fn connection(&mut self, state: ConnectionState) {
        self.reconnecting = matches!(
            state,
            ConnectionState::Connecting
                | ConnectionState::LoginRequired
                | ConnectionState::NoBrowser
                | ConnectionState::NoAppTab
                | ConnectionState::Failed(_)
        );
        if state == ConnectionState::Online {
            self.session_expired = false;
        }
        self.connection = Some(state);
        self.timing.update(self.wanted(), Instant::now());
    }

    pub fn live(&mut self, state: LiveState) {
        self.live = Some(state);
        self.timing.update(self.wanted(), Instant::now());
    }

    /// The reconnect page's line, worded as the banner words it.
    fn connection_line(&self) -> String {
        self.wanted()
            .filter(|kind| *kind != BannerKind::Connecting)
            .map(|kind| banner_text(kind, None).text)
            .unwrap_or_default()
    }

    pub fn show(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now()));
    }

    /// A status line that is not a notice, such as the demo's "Online (demo data)".
    pub(crate) fn quiet(&mut self, status: &str) {
        self.seen = status.to_owned();
    }

    /// Takes in the latest status line; each distinct one shows once. True when a notice appeared.
    pub fn observe(&mut self, status: &str) -> bool {
        if status == self.seen {
            return false;
        }
        self.seen = status.to_owned();
        if status.is_empty() {
            return false;
        }
        self.show(status.split(" · Read-only").next().unwrap_or(status));
        true
    }

    /// Expires the notice and shows or hides the banner once due. True when something changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let mut changed = false;
        if self
            .notice
            .as_ref()
            .is_some_and(|(_, shown)| now.duration_since(*shown) >= NOTICE_FOR)
        {
            self.notice = None;
            changed = true;
        }
        let before = self.timing.visible();
        self.timing.update(self.wanted(), now);
        changed || before != self.timing.visible()
    }
}

/// The splash's brand mark over the connection status. Its loops are capped opacity `Cycle`s
/// (`splash::mark`), so they don't redraw the window every frame.
pub fn reconnect<A: Actions + 'static>(s: &UiState<A>) -> El {
    let palette = active_palette();
    let title = tr("auth.banner.connecting");
    let line = s.toast.connection_line();
    col()
        .key("reconnecting")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(24.0)
        .child(crate::splash::mark(1.0))
        .child(crate::splash::title("reconnect-title", title).mt(8.0))
        .child(
            crate::splash::fading_line("reconnect-status", &line)
                .wrap()
                .mt(10.0),
        )
        .child(crate::splash::dots().mt(22.0))
        .children(s.toast.last_sync.map(|at| {
            text(tr("auth.banner.last_synced").replace(
                "%{time}",
                &app_backend::format::clock_label(&at.with_timezone(&Local)),
            ))
            .font(ts(12.0, 400.0))
            .color(rgb(palette.text_faint))
            .mt(18.0)
        }))
}

/// The amber strip for a bad connection, in the flow under the title bar.
pub fn banner<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    let kind = s.toast.timing.visible()?;
    let words = banner_text(kind, s.toast.last_sync);
    let palette = active_palette();
    let line = match &words.detail {
        Some(detail) => format!("{} {detail}", words.text),
        None => words.text.clone(),
    };
    // Retry needs the backend's retry handle; a sign-in banner signs in again.
    let action = words.action.filter(|_| match kind {
        BannerKind::Reconnecting | BannerKind::LiveUnavailable => s.toast.retry_ready,
        _ => true,
    });
    Some(
        row()
            .key("connection-banner")
            .h(32.0)
            .px(12.0)
            .mx(8.0)
            .mb(8.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(rgb(palette.amber).alpha(0.14))
            .child(sym("status_away", 14.0).color(rgb(palette.amber)))
            .child(
                text(line)
                    .font(ts(12.0, 400.0))
                    .color(rgb(palette.foreground))
                    .truncate()
                    .min_w(0.0)
                    .grow(1.0),
            )
            .children(action.map(|label| {
                crate::controls::button::<A>(
                    "live-retry",
                    &label,
                    crate::controls::Variant::Secondary,
                    crate::controls::Size::Sm,
                    move |s: &mut UiState<A>, _| match kind {
                        BannerKind::SignIn | BannerKind::UnsupportedAccount => s.actions.sign_in(),
                        _ => s.actions.retry_live(),
                    },
                )
            })),
    )
}

/// The strip offering a sign-in again once the session expired (`account_picker::open_picker`).
pub fn session_expired<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    if !s.toast.session_expired {
        return None;
    }
    let palette = active_palette();
    Some(
        row()
            .key("session-expired-banner")
            .h(32.0)
            .px(12.0)
            .mx(8.0)
            .mb(8.0)
            .gap(8.0)
            .center_y()
            .radius(8.0)
            .fill(rgb(palette.amber).alpha(0.14))
            .child(sym("status_away", 14.0).color(rgb(palette.amber)))
            .child(
                text(tr("rune.session_expired"))
                    .font(ts(12.0, 400.0))
                    .color(rgb(palette.foreground))
                    .truncate()
                    .min_w(0.0)
                    .grow(1.0),
            )
            .child(crate::controls::button::<A>(
                "session-sign-in",
                &tr("rune.sign_in_again"),
                crate::controls::Variant::Primary,
                crate::controls::Size::Sm,
                |s: &mut UiState<A>, _| crate::account_picker::open_picker(s, true),
            )),
    )
}

/// The notice, bottom right at the root.
pub fn layer<A: Actions + 'static>(s: &UiState<A>) -> Option<El> {
    let (message, _) = s.toast.notice.as_ref()?;
    let palette = active_palette();
    Some(
        row()
            .key("toast")
            .pin(None, None, Some(16.0), Some(16.0))
            .max_w(420.0)
            .px(14.0)
            .py(10.0)
            .gap(12.0)
            .center_y()
            .radius(8.0)
            .fill(rgb(palette.popup))
            .border(1.0, rgb(palette.border))
            .child(
                text(message.clone())
                    .font(ts(13.0, 400.0))
                    .color(rgb(palette.foreground))
                    .min_w(0.0),
            )
            .child(crate::controls::icon_button::<A>(
                "toast-close",
                "close",
                &tr("calls.model.dismiss"),
                false,
                |s: &mut UiState<A>, _| s.toast.notice = None,
            )),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_do_not_dismiss_reconnection_and_online_restores_content() {
        let mut state = State::default();
        state.connection(ConnectionState::Connecting);
        assert!(state.reconnecting);
        assert!(state.observe("Presence unavailable: offline"));
        assert!(state.reconnecting);
        state.connection(ConnectionState::LoginRequired);
        assert!(state.reconnecting);
        state.connection(ConnectionState::Online);
        assert!(!state.reconnecting);
    }

    #[test]
    fn notices_expire_and_a_lasting_bad_connection_raises_the_shared_banner() {
        let mut state = State::default();
        state.connection(ConnectionState::Online);
        assert!(state.notice.is_none() && state.timing.visible().is_none());
        state.observe("Could not rename chat: offline");
        assert_eq!(
            state.notice.as_ref().map(|n| n.0.as_str()),
            Some("Could not rename chat: offline")
        );
        let start = Instant::now();
        assert!(!state.tick(start));
        assert!(state.tick(start + NOTICE_FOR));
        assert!(state.notice.is_none());
        state.connection(ConnectionState::Failed("no network".into()));
        assert!(!state.tick(Instant::now()));
        assert!(state.tick(Instant::now() + state::connection_banner::SHOW_AFTER));
        assert_eq!(state.timing.visible(), Some(BannerKind::Offline));
    }
}
