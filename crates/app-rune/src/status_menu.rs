//! Own presence: the title-bar account button, its menu (availability, duration, reset, status
//! message) and the status message dialog, as `crates/app/src/views/status_menu.rs` and
//! `status_message_dialog.rs` do. State changes are optimistic; the bridge confirms through
//! `Update::OwnStatus`.

use app_backend::schemes::active_palette;
use app_backend::ui_locale::tr;
use chrono::{DateTime, Local, Utc};
use rune::*;
use state::data::presence_kind_of;
use state::notify::pause::menu_label as pause_menu_label;
use state::own_status::{
    NOTE_DURATIONS, NoteDuration, STATUS_CHOICES, STATUS_DURATIONS, choice_label, clamp_note,
    duration_target, end_of_day, presence_kind_for, state_summary, with_forced,
    work_location_label,
};
use teams_core::{ForcedAvailability, PresenceStatus, StatusNote, WorkLocationKind};

use crate::avatar::{Presence, person, rgb, status_glyph};
use crate::icons::sym;
use crate::types::Actions;
use crate::ui::{UiState, text, ts};

const MENU_WIDTH: f32 = 260.0;
const VIEW_ACCOUNT_URL: &str = "https://myaccount.microsoft.com";

/// A page below the account menu's top level. `Duration` sits under `Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Status,
    Duration,
    Pause,
    Location,
}

pub struct Me {
    pub user_id: String,
    pub name: String,
    pub email: String,
}

pub struct State {
    submenu: Option<Page>,
    pub me: Option<Me>,
    pub status: PresenceStatus,
    pub menu: bool,
    pub dialog: bool,
    pub note: TextEdit,
    pub note_span: NoteDuration,
    pub show_when_messaged: bool,
    /// The sign-out confirmation is open.
    pub sign_out: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            submenu: None,
            me: None,
            status: PresenceStatus::default(),
            menu: false,
            dialog: false,
            note: TextEdit::default(),
            note_span: NoteDuration::DEFAULT,
            show_when_messaged: false,
            sign_out: false,
        }
    }
}

/// The notification pause the shared state holds: a manual deadline and the weekly schedule.
struct Pause {
    until: Option<DateTime<Utc>>,
    manual: bool,
    scheduled: bool,
    weekly: bool,
}

impl Pause {
    fn of<A: Actions>(s: &UiState<A>) -> Self {
        let Some(app) = crate::view_chatlist::app(s) else {
            return Pause {
                until: None,
                manual: false,
                scheduled: false,
                weekly: false,
            };
        };
        let until = app.notifications_paused_until;
        Pause {
            until,
            manual: state::notify::pause::is_paused(until, Utc::now()),
            scheduled: app.weekly_pause.active(Local::now().naive_local()),
            weekly: app.weekly_pause.enabled,
        }
    }
}

fn close<A: Actions>(s: &mut UiState<A>) {
    s.own.menu = false;
    s.own.submenu = None;
}

fn presence_of(availability: teams_core::Availability) -> Option<Presence> {
    let kind = presence_kind_of(availability);
    (kind != Presence::Unknown).then_some(kind)
}

fn own_presence(status: &PresenceStatus) -> Option<Presence> {
    match status.forced {
        Some(forced) => Some(presence_kind_for(forced.kind)),
        None => presence_of(teams_core::Availability::from_service(&status.availability)),
    }
}

pub(crate) fn set_forced<A: Actions>(s: &mut UiState<A>, forced: Option<ForcedAvailability>) {
    s.own.status = with_forced(&s.own.status, forced);
    s.actions.set_availability(forced);
    s.own.menu = false;
    s.own.submenu = None;
}

/// The status row: the forced state with its end, else the live presence, worded by `state_summary`.
fn status_row_label(status: &PresenceStatus) -> String {
    let live = presence_kind_of(teams_core::Availability::from_service(&status.availability));
    let summary = state_summary(status, live, &Local::now());
    match summary.until {
        Some(until) => format!("{} {until}", summary.label),
        None => summary.label.to_owned(),
    }
}

fn save_note<A: Actions>(s: &mut UiState<A>) {
    let text: String = clamp_note(s.own.note.text.trim());
    let note = (!text.is_empty()).then(|| StatusNote {
        text,
        show_when_messaged: s.own.show_when_messaged,
        expires_at: s.own.note_span.expires_at(Local::now()),
    });
    s.own.status.note = note.clone();
    s.actions.set_status_note(note);
    s.own.dialog = false;
}

/// The title-bar button: the user's photo with their presence dot.
pub fn account_button<A: Actions + 'static>(s: &UiState<A>) -> El {
    let (name, id) = s.own.me.as_ref().map_or(("You", None), |me| {
        (me.name.as_str(), Some(me.user_id.as_str()))
    });
    row()
        .key("title-account")
        .no_window_drag()
        .size(36.0, 36.0)
        .radius(18.0)
        .center()
        .hover(rgb(active_palette().row_hover))
        .on_press(|s: &mut UiState<A>| {
            s.own.menu = !s.own.menu;
            s.own.submenu = None;
        })
        .label("Account and status")
        .child(person(s, name, id, 28.0, own_presence(&s.own.status)))
}

/// The open menu and dialog, to be added at the root so they draw above everything.
pub fn layer<A: Actions + 'static>(s: &UiState<A>) -> Vec<El> {
    let mut layers = Vec::new();
    if s.own.menu {
        layers.push(menu(s));
    }
    if s.own.dialog {
        layers.push(dialog(s));
    }
    if s.own.sign_out {
        layers.push(sign_out_dialog(s));
    }
    layers
}

fn item<A: Actions + 'static>(
    key: &str,
    glyph: Option<(&str, Color)>,
    label: &str,
    checked: bool,
    press: impl Fn(&mut UiState<A>) + 'static,
) -> El {
    // The shared row owns the geometry, role, hover and checked state. Its glyph slot uses the
    // row ink, so a coloured presence dot is overlaid in the same 14 pt slot instead.
    let mut row = crate::controls::menu_item::<A>(key, label, None, checked, press).pl(34.0);
    if let Some((name, color)) = glyph {
        row = row.child(sym(name, 14.0).color(color).absolute(10.0, 9.0));
    }
    row
}

fn menu<A: Actions + 'static>(s: &UiState<A>) -> El {
    if let Some(page) = s.own.submenu {
        return submenu(s, page);
    }
    let palette = active_palette();
    let muted = rgb(palette.text_muted);
    let mut header = col().grow(1.0).min_w(0.0);
    let (name, id, email) = s.own.me.as_ref().map_or(("", None, ""), |me| {
        (
            me.name.as_str(),
            Some(me.user_id.as_str()),
            me.email.as_str(),
        )
    });
    header = header
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    text(name.to_owned())
                        .font(ts(14.0, 600.0))
                        .color(rgb(palette.foreground))
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                // Top right of the account card, where Teams puts it.
                .children((!s.read_only).then(|| {
                    crate::controls::button::<A>(
                        "status-menu-sign-out",
                        &tr("status_menu.sign_out"),
                        crate::controls::Variant::Menu,
                        crate::controls::Size::Sm,
                        |s: &mut UiState<A>, _| ask_sign_out(s),
                    )
                })),
        )
        .child(
            text(email.to_owned())
                .font(ts(12.0, 400.0))
                .color(muted)
                .truncate(),
        )
        .child(crate::controls::button::<A>(
            "status-menu-view-account",
            &tr("status_menu.view_account"),
            crate::controls::Variant::Menu,
            crate::controls::Size::Sm,
            |s: &mut UiState<A>, tx: &mut Tx| crate::rich_text::open(s, tx, VIEW_ACCOUNT_URL),
        ));
    if let Some(note) = &s.own.status.note {
        header = header.child(
            text(note.text.clone())
                .key("status-current-note")
                .font(ts(12.0, 400.0))
                .color(rgb(palette.text_soft))
                .truncate(),
        );
    }
    let presence = own_presence(&s.own.status);
    let mut menu = col()
        .key("status-menu")
        .w(MENU_WIDTH)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(rgb(palette.popup))
        .border(1.0, rgb(palette.border))
        .anchored("title-account", Side::Bottom, Align::End, 4.0)
        .modal(true, |s: &mut UiState<A>| s.own.menu = false)
        .child(
            row()
                .w_full()
                .padding(6.0)
                .gap(10.0)
                .center_y()
                .child(person(s, name, id, 40.0, presence))
                .child(header),
        )
        .child(el().w_full().h(1.0).fill(rgb(palette.border)))
        .child(item(
            "status-current",
            presence.map(status_glyph),
            &status_row_label(&s.own.status),
            false,
            |s: &mut UiState<A>| s.own.submenu = Some(Page::Status),
        ));
    let pause = Pause::of(s);
    let pause_glyph = if pause.manual || pause.scheduled {
        "notifications_off"
    } else {
        "notifications"
    };
    menu = menu.child(item(
        "status-pause",
        Some((pause_glyph, muted)),
        &pause_menu_label(pause.until, Local::now(), pause.scheduled),
        false,
        |s: &mut UiState<A>| s.own.submenu = Some(Page::Pause),
    ));
    if !s.read_only {
        menu = menu.child(item(
            "status-work-location",
            Some(("location_on", muted)),
            &work_location_label(s.own.status.work_location),
            false,
            |s: &mut UiState<A>| s.own.submenu = Some(Page::Location),
        ));
    }
    menu.child(item(
        "status-message",
        Some(("edit", muted)),
        &tr("status_menu.set_status_message"),
        false,
        |s: &mut UiState<A>| {
            s.own.note = TextEdit::new(
                s.own
                    .status
                    .note
                    .as_ref()
                    .map(|note| note.text.clone())
                    .unwrap_or_default(),
            );
            s.own.show_when_messaged = s
                .own
                .status
                .note
                .as_ref()
                .is_some_and(|note| note.show_when_messaged);
            s.own.menu = false;
            s.own.dialog = true;
        },
    ))
    .child(el().w_full().h(1.0).fill(rgb(palette.border)))
    .child(item(
        "status-switch-account",
        None,
        &tr("status_menu.switch_account"),
        false,
        |s: &mut UiState<A>| {
            s.own.menu = false;
            crate::account_picker::open_picker(s, false);
        },
    ))
}

/// A second-level page: pause, work location, or the status states with Duration and Reset.
/// Duration is one level further down, so its Back row returns to the status page.
fn submenu<A: Actions + 'static>(s: &UiState<A>, page: Page) -> El {
    let palette = active_palette();
    let muted = rgb(palette.text_muted);
    let back = (page == Page::Duration).then_some(Page::Status);
    let mut menu = col()
        .key("status-menu")
        .w(MENU_WIDTH)
        .padding(6.0)
        .gap(2.0)
        .radius(8.0)
        .fill(rgb(palette.popup))
        .border(1.0, rgb(palette.border))
        .anchored("title-account", Side::Bottom, Align::End, 4.0)
        .modal(true, |s: &mut UiState<A>| {
            s.own.menu = false;
            s.own.submenu = None;
        })
        .child(item(
            "status-back",
            Some(("keyboard_arrow_left", muted)),
            &tr("conversation.details.back"),
            false,
            move |s: &mut UiState<A>| s.own.submenu = back,
        ));
    match page {
        Page::Pause => {
            for (index, span) in STATUS_DURATIONS.into_iter().enumerate() {
                menu = menu.child(item(
                    &format!("pause-for-{index}"),
                    None,
                    &span.label(),
                    false,
                    move |s: &mut UiState<A>| {
                        let until = span.expires_at(Local::now());
                        crate::view_chatlist::update(s, |state, cx| {
                            state.pause_notifications(until, cx)
                        });
                        close(s);
                    },
                ));
            }
            let pause = Pause::of(s);
            if pause.weekly {
                menu = menu
                    .child(el().w_full().h(1.0).fill(rgb(palette.border)))
                    .child(item(
                        "pause-weekly",
                        Some(("notifications", muted)),
                        &tr("settings.notifications.weekly_pause"),
                        false,
                        |s: &mut UiState<A>| {
                            close(s);
                            s.settings.section = crate::settings::Section::Notifications;
                            crate::screens::navigate(s, crate::screens::Screen::Settings);
                        },
                    ));
            }
            if pause.manual {
                let label = if pause.scheduled {
                    tr("settings.notifications.end_manual")
                } else {
                    tr("status_menu.resume_notifications")
                };
                menu = menu
                    .child(el().w_full().h(1.0).fill(rgb(palette.border)))
                    .child(item(
                        "pause-resume",
                        None,
                        &label,
                        false,
                        |s: &mut UiState<A>| {
                            crate::view_chatlist::update(s, |state, cx| {
                                state.resume_notifications(cx)
                            });
                            close(s);
                        },
                    ));
            }
        }
        Page::Location => {
            menu = menu.child(
                text(tr("status_menu.work_location_today"))
                    .font(ts(11.0, 600.0))
                    .color(muted)
                    .px(8.0)
                    .pt(6.0),
            );
            for (key, label, kind) in [
                ("office", tr("status_menu.office"), WorkLocationKind::Office),
                ("remote", tr("status_menu.remote"), WorkLocationKind::Remote),
            ] {
                menu = menu.child(item(
                    &format!("work-location-{key}"),
                    None,
                    &label,
                    s.own.status.work_location.map(|location| location.kind) == Some(kind),
                    move |s: &mut UiState<A>| {
                        let location = Some((kind, end_of_day(&Local::now())));
                        s.actions.set_work_location(location);
                        s.own.menu = false;
                        s.own.submenu = None;
                    },
                ));
            }
            if s.own.status.work_location.is_some() {
                menu = menu
                    .child(el().w_full().h(1.0).fill(rgb(palette.border)))
                    .child(item(
                        "work-location-clear",
                        None,
                        &tr("status_menu.clear_work_location"),
                        false,
                        |s: &mut UiState<A>| {
                            s.actions.set_work_location(None);
                            s.own.menu = false;
                            s.own.submenu = None;
                        },
                    ));
            }
        }
        Page::Status => {
            let current = s.own.status.forced.map(|forced| forced.kind);
            for kind in STATUS_CHOICES {
                let (glyph, color) = status_glyph(presence_kind_for(kind));
                menu = menu.child(item(
                    &format!("status-{}", kind.code()),
                    Some((glyph, color)),
                    &choice_label(kind),
                    current == Some(kind),
                    move |s: &mut UiState<A>| {
                        set_forced(
                            s,
                            Some(ForcedAvailability {
                                kind,
                                expires_at: None,
                            }),
                        );
                    },
                ));
            }
            // Duration only applies to a forced state, so it is shown disabled without one, as GPUI does.
            let target = duration_target(&s.own.status);
            let mut duration = item(
                "status-duration",
                None,
                &tr("status_menu.duration"),
                false,
                move |s: &mut UiState<A>| {
                    if target.is_some() {
                        s.own.submenu = Some(Page::Duration);
                    }
                },
            );
            if target.is_none() {
                duration = duration.opacity(0.4).disabled(true);
            }
            menu = menu
                .child(el().w_full().h(1.0).fill(rgb(palette.border)))
                .child(duration)
                .child(item(
                    "status-reset",
                    Some(("close", muted)),
                    &tr("status_menu.reset_status"),
                    false,
                    |s: &mut UiState<A>| set_forced(s, None),
                ));
        }
        Page::Duration => {
            if let Some(kind) = duration_target(&s.own.status) {
                for (index, span) in STATUS_DURATIONS.into_iter().enumerate() {
                    menu = menu.child(item(
                        &format!("status-for-{index}"),
                        None,
                        &span.label(),
                        false,
                        move |s: &mut UiState<A>| {
                            set_forced(
                                s,
                                Some(ForcedAvailability {
                                    kind,
                                    expires_at: Some(span.expires_at(Local::now())),
                                }),
                            );
                        },
                    ));
                }
            }
        }
    }
    menu
}

/// The demo and a `--database` run cannot sign out and say so; otherwise asks first.
fn ask_sign_out<A: Actions>(s: &mut UiState<A>) {
    close(s);
    let demo = crate::view_chatlist::app(s).is_some_and(|app| app.mode.demo);
    match state::sign_out::unavailable(demo, std::env::args()) {
        Some(key) => s.toast.show(tr(key)),
        None => s.own.sign_out = true,
    }
}

fn sign_out_dialog<A: Actions + 'static>(s: &UiState<A>) -> El {
    let palette = active_palette();
    let in_call = s
        .calls
        .state
        .as_ref()
        .is_some_and(calling::CallState::is_active);
    let sheet = col()
        .key("sign-out-dialog")
        .w(420.0)
        .padding(20.0)
        .gap(12.0)
        .radius(8.0)
        .fill(rgb(palette.popup))
        .role("dialog")
        .label(tr("sign_out.title"))
        .modal(true, |s: &mut UiState<A>| s.own.sign_out = false)
        .child(
            text(tr("sign_out.title"))
                .font(ts(16.0, 600.0))
                .color(rgb(palette.foreground)),
        )
        .child(
            text(state::sign_out::confirm_body(in_call))
                .font(ts(13.0, 400.0))
                .color(rgb(palette.text_soft))
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(crate::screens::button(
                    &tr("common.cancel"),
                    "sign-out-cancel",
                    |s: &mut UiState<A>, _| s.own.sign_out = false,
                ))
                .child(crate::screens::button(
                    &tr("status_menu.sign_out"),
                    "sign-out-confirm",
                    |s: &mut UiState<A>, tx| {
                        s.own.sign_out = false;
                        // Quitting hangs up a running call (`main`'s `on_quit`).
                        match s.actions.sign_out() {
                            Ok(()) => tx.quit(),
                            Err(error) => s
                                .toast
                                .show(tr("notice.generic_detail").replace("%{detail}", &error)),
                        }
                    },
                )),
        );
    el().key("sign-out-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .child(sheet)
}

fn dialog<A: Actions + 'static>(s: &UiState<A>) -> El {
    let palette = active_palette();
    let mut spans = row().gap(6.0);
    for (index, span) in NOTE_DURATIONS.into_iter().enumerate() {
        spans = spans.child(crate::controls::chip::<A>(
            &format!("note-span-{index}"),
            &span.label(),
            s.own.note_span == span,
            move |s: &mut UiState<A>| s.own.note_span = span,
        ));
    }
    let when = s.own.show_when_messaged;
    let sheet = col()
        .key("status-dialog")
        .w(420.0)
        .padding(20.0)
        .gap(12.0)
        .radius(8.0)
        .fill(rgb(palette.popup))
        .role("dialog")
        .label(tr("status_menu.set_status_message"))
        .modal(true, |s: &mut UiState<A>| s.own.dialog = false)
        .child(
            text(tr("status_menu.set_status_message"))
                .font(ts(16.0, 600.0))
                .color(rgb(palette.foreground)),
        )
        .child(
            text_input(&s.own.note, ts(14.0, 400.0))
                .key("status-note")
                .label(tr("status_menu.set_status_message"))
                .placeholder(tr("status.placeholder"), rgb(palette.text_muted))
                .color(rgb(palette.foreground))
                .w_full()
                .padding(8.0)
                .radius(6.0)
                .fill(rgb(palette.surface))
                .on_edit(|s: &mut UiState<A>| &mut s.own.note),
        )
        .child(
            text(tr("status.clear_after"))
                .font(ts(12.0, 400.0))
                .color(rgb(palette.text_muted)),
        )
        .child(spans)
        .child(item(
            "note-show-when",
            Some((if when { "check" } else { "add" }, rgb(palette.foreground))),
            &tr("status.show_when_messaged"),
            false,
            |s: &mut UiState<A>| s.own.show_when_messaged = !s.own.show_when_messaged,
        ))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .justify_end()
                .child(crate::screens::button(
                    &tr("status.clear_message"),
                    "note-clear",
                    |s: &mut UiState<A>, _| {
                        s.own.note = TextEdit::new("");
                        save_note(s);
                    },
                ))
                .child(crate::screens::button(
                    &tr("common.done"),
                    "note-save",
                    |s: &mut UiState<A>, _| save_note(s),
                )),
        );
    el().key("status-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .child(sheet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, TimeZone};

    #[test]
    fn spans_end_on_the_local_calendar() {
        let zone = FixedOffset::east_opt(2 * 3600).unwrap();
        // Wednesday 14 October 2026, 14:00 local.
        let now = zone.with_ymd_and_hms(2026, 10, 14, 14, 0, 0).unwrap();
        assert_eq!(
            NoteDuration::OneHour.expires_at(now),
            Some(Utc.with_ymd_and_hms(2026, 10, 14, 13, 0, 0).unwrap())
        );
        assert_eq!(
            NoteDuration::Today.expires_at(now).unwrap().date_naive(),
            chrono::NaiveDate::from_ymd_opt(2026, 10, 14).unwrap()
        );
        assert_eq!(
            NoteDuration::ThisWeek.expires_at(now).unwrap().date_naive(),
            chrono::NaiveDate::from_ymd_opt(2026, 10, 17).unwrap()
        );
        assert_eq!(NoteDuration::Never.expires_at(now), None);
    }

    #[test]
    fn the_pause_page_follows_the_shared_pause_and_weekly_schedule() {
        use crate::view_chatlist::tests::{click, demo};
        use chrono::{NaiveTime, Timelike};
        let mut rt = demo();
        click(&mut rt, "title-account");
        click(&mut rt, "status-pause");
        assert!(rt.find("pause-weekly").is_none() && rt.find("pause-resume").is_none());
        click(&mut rt, "pause-for-0");
        let app = &mut rt.state.app.as_mut().expect("hosted").state;
        assert!(
            app.notifications_paused(Utc::now()),
            "pausing goes through the shared state"
        );
        // A schedule running now: from the last half hour for an hour.
        let time = Local::now().time();
        let start = NaiveTime::from_hms_opt(time.hour(), time.minute() / 30 * 30, 0).unwrap();
        app.weekly_pause = state::notify::pause::WeeklyPause {
            enabled: true,
            days: 0b111_1111,
            start,
            end: start + chrono::Duration::hours(1),
        };
        click(&mut rt, "title-account");
        click(&mut rt, "status-pause");
        let label = |rt: &rune::Runtime<_>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .and_then(|e| e.label)
        };
        assert_eq!(
            label(&rt, "pause-resume"),
            Some(tr("settings.notifications.end_manual"))
        );
        click(&mut rt, "pause-resume");
        let app = &rt.state.app.as_ref().expect("hosted").state;
        assert_eq!(app.notifications_paused_until, None);
        assert!(
            app.notifications_paused(Utc::now()),
            "the schedule still pauses"
        );
        click(&mut rt, "title-account");
        click(&mut rt, "status-pause");
        click(&mut rt, "pause-weekly");
        assert_eq!(
            rt.state.settings.section,
            crate::settings::Section::Notifications
        );
        assert_eq!(rt.state.screens.screen, crate::screens::Screen::Settings);
    }
}

/// Runtime tests for the presence, profile and toast views, which share one fake backend.
#[cfg(test)]
mod runtime_tests {
    use crate::types::{Actions, ChatRow, MessageRow, SendTarget, Update};
    use crate::ui::{UiState, view};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::cell::RefCell;
    use teams_core::{ForcedAvailability, StatusNote};

    #[derive(Default)]
    struct Fake {
        calls: RefCell<Vec<String>>,
    }

    impl Actions for Fake {
        fn open(&self, id: &str) {
            self.calls.borrow_mut().push(format!("open {id}"));
        }
        fn send(&self, _: SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
        fn set_availability(&self, forced: Option<ForcedAvailability>) {
            self.calls.borrow_mut().push(format!(
                "availability {:?}",
                forced.map(|forced| forced.kind)
            ));
        }
        fn set_status_note(&self, note: Option<StatusNote>) {
            self.calls
                .borrow_mut()
                .push(format!("note {:?}", note.map(|note| note.text)));
        }
        fn load_profile(&self, id: &str) {
            self.calls.borrow_mut().push(format!("profile {id}"));
        }
        fn open_direct(&self, id: &str) {
            self.calls.borrow_mut().push(format!("direct {id}"));
        }
        fn call_person(&self, id: &str, name: &str) {
            self.calls.borrow_mut().push(format!("call {id} {name}"));
        }
        fn sign_out(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("sign out".into());
            Err("locked".into())
        }
    }

    fn rt() -> Runtime<UiState<Fake>> {
        let mut rt = Runtime::new(
            UiState::new(Fake::default()),
            view::<Fake>,
            (1000.0, 700.0),
            Env {
                system_dark: false,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut Runtime<UiState<Fake>>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn apply(rt: &mut Runtime<UiState<Fake>>, update: Update) {
        rt.update(|s, _| s.apply(update));
        rt.frame(1.0 / 60.0);
    }

    fn calls(rt: &Runtime<UiState<Fake>>) -> Vec<String> {
        rt.state.actions.calls.borrow().clone()
    }

    fn open_chat_with_message(rt: &mut Runtime<UiState<Fake>>) {
        apply(
            rt,
            Update::Chats(vec![ChatRow {
                id: "a".into(),
                title: "Ada".into(),
                preview: String::new(),
                unread: false,
                when: String::new(),
            }]),
        );
        rt.update(|s, tx| crate::ui::open_chat(s, "a", tx));
        rt.frame(1.0 / 60.0);
        let row = MessageRow {
            forwarded: false,
            importance: Default::default(),
            created_at: Default::default(),
            sender_id: Some("u1".into()),
            system: false,
            id: "m".into(),
            reply_to_id: None,
            deleted: false,
            can_delete: false,
            reactions: vec![],
            sender: "Ada".into(),
            when: "14:06".into(),
            text: "hi".into(),
            mine: false,
            media: Default::default(),
        };
        apply(
            rt,
            Update::Messages {
                conversation_id: "a".into(),
                rows: vec![row],
            },
        );
    }

    #[test]
    fn the_account_menu_sets_availability_and_resets() {
        let mut rt = rt();
        apply(
            &mut rt,
            Update::Me {
                user_id: "me".into(),
                name: "Me Myself".into(),
                email: "me@x.com".into(),
            },
        );
        assert!(rt.find("status-menu").is_none());
        click(&mut rt, "title-account");
        assert!(rt.find("status-menu").is_some());
        click(&mut rt, "status-current");
        click(&mut rt, "status-Busy");
        assert_eq!(calls(&rt), ["availability Some(Busy)"]);
        assert!(rt.find("status-menu").is_none(), "picking closes the menu");
        assert_eq!(rt.state.own.status.availability, "Busy");
        click(&mut rt, "title-account");
        assert!(
            rt.find("status-current").is_some(),
            "reopens at the top level"
        );
        click(&mut rt, "status-current");
        click(&mut rt, "status-duration");
        assert!(
            rt.find("status-for-0").is_some(),
            "a forced state offers durations"
        );
        click(&mut rt, "status-back");
        assert!(
            rt.find("status-duration").is_some() && rt.find("status-for-0").is_none(),
            "Back returns to the status page"
        );
        click(&mut rt, "status-reset");
        assert_eq!(calls(&rt)[1], "availability None");
    }

    #[test]
    fn the_top_level_menu_lists_status_pause_location_message_then_switch_account() {
        let mut rt = rt();
        click(&mut rt, "title-account");
        let elements = rt.elements();
        let root = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-menu"))
            .expect("menu");
        let prefix = format!("{}/", root.path);
        let rows: Vec<&str> = elements
            .iter()
            .filter(|e| e.role == "menuitem" && e.path.starts_with(&prefix))
            .filter_map(|e| e.key.as_deref())
            .collect();
        assert_eq!(
            rows,
            [
                "status-current",
                "status-pause",
                "status-work-location",
                "status-message",
                "status-switch-account"
            ]
        );
        let view = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-menu-view-account"))
            .expect("View account link");
        assert_eq!(view.label.as_deref(), Some("View account"));
        assert!(
            view.focusable && view.role == "button",
            "reachable from the keyboard"
        );
    }

    #[test]
    fn the_status_submenu_lists_the_six_states_then_duration_and_reset() {
        let mut rt = rt();
        click(&mut rt, "title-account");
        click(&mut rt, "status-current");
        let elements = rt.elements();
        let root = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-menu"))
            .expect("menu");
        let prefix = format!("{}/", root.path);
        let rows: Vec<&str> = elements
            .iter()
            .filter(|e| e.role == "menuitem" && e.path.starts_with(&prefix))
            .filter_map(|e| e.key.as_deref())
            .collect();
        assert_eq!(rows.len(), 9, "Back, six states, Duration, Reset: {rows:?}");
        assert_eq!(rows.first(), Some(&"status-back"));
        assert_eq!(&rows[7..], &["status-duration", "status-reset"]);
        let duration = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-duration"))
            .expect("Duration row");
        assert!(
            duration.opacity < 1.0,
            "Duration is dimmed without a forced state"
        );
    }

    #[test]
    fn presence_rows_and_the_submenu_back_row_are_accessible_menu_items() {
        let mut rt = rt();
        click(&mut rt, "title-account");
        click(&mut rt, "status-current");
        let elements = rt.elements();
        let busy = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-Busy"))
            .expect("Busy row");
        assert_eq!(busy.role, "menuitem");
        assert_eq!(busy.label.as_deref(), Some("Busy"));
        assert!(busy.focusable);
        assert_eq!(busy.fill.a, 0.0, "menu rows are unfilled");

        click(&mut rt, "status-Busy");
        click(&mut rt, "title-account");
        click(&mut rt, "status-current");
        let elements = rt.elements();
        let busy = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-Busy"))
            .expect("Busy row");
        assert!(
            busy.item_selected,
            "the checked presence is exposed as a selected row"
        );

        // Opening the pause submenu draws a registered back arrow, not a missing glyph.
        click(&mut rt, "status-back");
        click(&mut rt, "status-pause");
        assert!(
            rt.find("status-back").is_some(),
            "pause submenu exposes Back"
        );
        let elements = rt.elements();
        let back = elements
            .iter()
            .find(|e| e.key.as_deref() == Some("status-back"))
            .expect("Back row");
        assert_eq!(back.role, "menuitem");
        assert_eq!(back.label.as_deref(), Some("Back"));
        assert!(back.focusable);
        click(&mut rt, "status-back");
        assert!(
            rt.find("status-back").is_none(),
            "Back returns to the top-level menu"
        );
    }

    #[test]
    fn sign_out_asks_first_and_reports_a_failed_restart() {
        let mut rt = rt();
        click(&mut rt, "title-account");
        click(&mut rt, "status-menu-sign-out");
        assert!(rt.find("status-menu").is_none() && rt.find("sign-out-dialog").is_some());
        click(&mut rt, "sign-out-cancel");
        assert!(rt.find("sign-out-dialog").is_none());
        assert!(calls(&rt).is_empty(), "cancel signs nothing out");
        click(&mut rt, "title-account");
        click(&mut rt, "status-menu-sign-out");
        click(&mut rt, "sign-out-confirm");
        assert_eq!(calls(&rt), ["sign out"]);
        assert!(rt.find("toast").is_some(), "a failed restart says why");
    }

    #[test]
    fn the_demo_cannot_sign_out() {
        let mut rt = crate::view_chatlist::tests::demo();
        crate::view_chatlist::tests::click(&mut rt, "title-account");
        crate::view_chatlist::tests::click(&mut rt, "status-menu-sign-out");
        assert!(rt.find("sign-out-dialog").is_none());
        assert!(rt.find("toast").is_some());
    }

    #[test]
    fn the_status_message_dialog_saves_text() {
        let mut rt = rt();
        click(&mut rt, "title-account");
        click(&mut rt, "status-message");
        assert!(rt.find("status-dialog").is_some());
        click(&mut rt, "status-note");
        rt.key(KeyEvent {
            key: Key::Text("Heads down".into()),
            mods: Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        click(&mut rt, "note-save");
        assert_eq!(calls(&rt), ["note Some(\"Heads down\")"]);
        assert!(rt.find("status-dialog").is_none());
        assert_eq!(
            rt.state
                .own
                .status
                .note
                .as_ref()
                .map(|note| note.text.as_str()),
            Some("Heads down")
        );
    }

    #[test]
    fn clicking_a_sender_opens_the_profile_card_with_chat_and_call() {
        let mut rt = rt();
        open_chat_with_message(&mut rt);
        click(&mut rt, "avatar-m");
        assert!(rt.find("profile-card").is_some());
        assert_eq!(calls(&rt).last().map(String::as_str), Some("profile u1"));
        assert!(rt.find("profile-loading").is_some());
        let profile = teams_core::PersonProfile {
            user_id: "u1".into(),
            display_name: Some("Ada Lovelace".into()),
            job_title: Some("Engineer".into()),
            department: None,
            company: None,
            office_location: None,
            email: Some("ada@x.com".into()),
            user_principal_name: None,
            work_phones: vec![],
            mobile_phone: None,
            manager: None,
            direct_reports: vec![],
            time_zone: None,
            availability: None,
            status_message: None,
            out_of_office: Some("  ".into()),
            work_location: None,
        };
        apply(
            &mut rt,
            Update::Profile {
                user_id: "u1".into(),
                result: Ok(profile),
            },
        );
        assert!(
            rt.find("profile-job").is_some()
                && rt.find("profile-note").is_some()
                && rt.find("profile-email").is_some()
                && rt.find("profile-loading").is_none()
        );
        click(&mut rt, "profile-call");
        assert_eq!(
            calls(&rt).last().map(String::as_str),
            Some("call u1 Ada Lovelace")
        );
        assert!(rt.find("profile-card").is_none());
        click(&mut rt, "name-m");
        click(&mut rt, "profile-chat");
        assert_eq!(calls(&rt).last().map(String::as_str), Some("direct u1"));
    }

    #[test]
    fn status_notices_show_a_toast_and_failure_shows_reconnection() {
        let mut rt = rt();
        apply(
            &mut rt,
            Update::Connection(app_backend::backend::ConnectionState::Online),
        );
        assert!(rt.find("toast").is_none());
        apply(
            &mut rt,
            Update::Status("Could not rename chat: offline".into()),
        );
        assert!(rt.find("toast").is_some());
        click(&mut rt, "toast-close");
        assert!(rt.find("toast").is_none());
        apply(
            &mut rt,
            Update::Connection(app_backend::backend::ConnectionState::Failed(
                "no network".into(),
            )),
        );
        assert!(
            rt.find("connection-banner").is_none(),
            "not before it lasted"
        );
        rt.update(|s, _| {
            s.toast
                .tick(std::time::Instant::now() + std::time::Duration::from_secs(5));
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("reconnecting").is_some());
        assert!(rt.find("messages").is_none());
    }
}
