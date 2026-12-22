#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Rusty Teams on Rune: chat list, conversation and composer on the real backend.
//! Run with `--help` for account, browser and demo options.

mod account_picker;
mod accounts;
mod agent_panel;
mod agent_runs;
mod agent_settings;
mod app_host;
mod arguments;
mod avatar;
mod bridge;
mod calendar_grid;
mod call_window;
mod calls;
mod calls_backend;
mod card_state;
mod cards;
mod chat_menu;
mod chat_window;
mod cloud_picker;
mod composed;
mod controls;
mod desktop_toast;
mod emoji_picker;
mod find;
mod formatting;
mod gif_picker;
mod icons;
mod image_viewer;
mod inline_compose;
mod library;
mod link_preview;
mod media;
mod meeting_form;
mod members;
mod mentions;
mod message_menu;
mod new_chat;
mod notifications;
mod outbox;
mod profile;
mod quick_views;
mod reactions;
mod reminders;
mod rich_text;
mod schedule;
mod screens;
mod search;
mod settings;
mod settings_backend;
mod shortcuts;
mod slash;
mod sound;
mod splash;
mod status_menu;
mod switcher;
mod taskbar;
mod team_menu;
mod teams;
mod theme;
mod toast;
mod translation;
mod tray;
mod types;
mod ui;
mod updates;
mod video;
mod view_channels;
mod view_chatlist;
mod view_chrome;
mod view_composer;
mod view_header;
mod view_messages;
mod voice;
mod window_icon;

use std::sync::OnceLock;

use arguments::Arguments;
use bridge::Bridge;
use rune::*;
use types::{Actions, SendTarget, Update};
use ui::UiState;

const TITLE: &str = "Rusty Teams";
const SIZE: (f32, f32) = (1100.0, 700.0);

/// `init` takes no arguments and runs before `setup` hands out the waker, so both go through statics.
static WAKER: OnceLock<Waker> = OnceLock::new();
static ARGUMENTS: OnceLock<Arguments> = OnceLock::new();
/// What a sign-out left undone at this start (`state::sign_out::finish_pending`), as a text key.
static SIGN_OUT_NOTICE: OnceLock<&'static str> = OnceLock::new();

fn init() -> UiState<Bridge> {
    let arguments = ARGUMENTS
        .get()
        .expect("arguments are parsed before creating the window");
    let bridge = Bridge::start(
        arguments.database.clone(),
        arguments.no_sso,
        arguments.read_only,
        arguments.endpoint.clone(),
        || {
            if let Some(wake) = WAKER.get() {
                wake();
            }
        },
    );
    let mut state = UiState::new(bridge);
    if let Some(store) = state.actions.store() {
        state.settings.locale = app_backend::ui_locale::load(&store);
    }
    app_host::attach(
        &mut state,
        std::sync::Arc::new(|| {
            if let Some(wake) = WAKER.get() {
                wake();
            }
        }),
    );
    state.starting = true;
    state.from_splash = true;
    state.launch_command = arguments.command.clone();
    // The stored preferences are queued already; startup reads them (tray, close to tray).
    for update in state.actions.poll() {
        state.apply(update);
    }
    if let Some(key) = SIGN_OUT_NOTICE.get() {
        state.toast.show(app_backend::ui_locale::tr(key));
    }
    state.apply(Update::Connection(
        app_backend::backend::ConnectionState::Connecting,
    ));
    state
}

fn setup(_: &mut UiState<Bridge>, wake: Waker) {
    let _ = WAKER.set(wake.clone());
    // Updates may have been queued before the waker existed.
    wake();
    app_backend::runtime::handle().spawn(async {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
        loop {
            interval.tick().await;
            if let Some(wake) = WAKER.get() {
                wake();
            }
        }
    });
}

fn poll(s: &mut UiState<Bridge>, _now: f64, tx: &mut Tx) -> bool {
    if let Some(bytes) = s.media.clipboard_image.take() {
        if let Some(image) = ClipboardImage::from_png(bytes) {
            tx.copy_rich(ClipboardContent::default().with_image(image));
        } else {
            s.toast.show("The image is too large for the clipboard");
        }
    }
    if s.media.voice.is_playing() {
        tx.wake_after(std::time::Duration::from_millis(100));
    }
    let now = std::time::Instant::now();
    let input = app_backend::user_activity::latest_input(
        rune::last_input(),
        app_backend::user_activity::system_idle(),
        now,
    );
    s.actions
        .set_activity(app_backend::user_activity::is_active(
            input,
            now,
            app_backend::user_activity::IDLE_AFTER,
        ));
    let focused = rune_notify::app_focused();
    let chat = focused.then(|| s.foreground_chat()).flatten();
    s.actions.set_foreground(
        chat,
        s.calls
            .state
            .as_ref()
            .is_some_and(calling::CallState::is_active),
    );
    s.mark_visible_read(focused);
    view_composer::persist_draft(s);
    chat_window::prune(s);
    let app_changed = app_host::frame(s, tx);
    let updates = s.actions.poll();
    // Arrivals animate in the one commit that adds them (`view_messages::snappy`).
    s.appearing.clear();
    let before = s.typing.len();
    s.typing
        .retain(|_, event| (chrono::Utc::now() - event.received_at).num_seconds() < 8);
    let changed = app_changed
        || !updates.is_empty()
        || s.typing.len() != before
        || s.media.voice.is_playing();
    for update in updates {
        if let Update::PopOutChat(id) = update {
            chat_window::open(s, id);
            continue;
        }
        chat_window::forward(s, &update);
        if let Some(window) = &s.call_window {
            if matches!(&update, Update::VideoReady) {
                window.video(s.actions.take_video());
                continue;
            }
            window.forward(&update);
        }
        s.apply(update);
    }
    if let Some(window) = &mut s.call_window {
        window.sync(&s.calls);
    }
    s.media.trim(now);
    chat_menu::drain(s, tx);
    if let Some(link) = s.chatlist.copy_link.take() {
        tx.copy(link);
        s.toast.show("Link copied");
    }
    // Direct writes to `status` (media errors) do not pass through `apply`.
    let status = s.status.clone();
    let noticed = s.toast.observe(&status);
    let ticked = s.toast.tick(now);
    if let Some(command) = s.launch_command.take() {
        command.run(s, tx);
    }
    let opened = notifications::open_pending(s, tx);
    find::restore_position(s, tx);
    if opened {
        rune_notify::bring_to_front();
    }
    let call_changed = calls::poll(s, _now, tx);
    let reminded = reminders::poll(s, chrono::Utc::now());
    let translated = translation::poll(s);
    notifications::ring(s);
    // Every input of the count arrives through `apply`; counting rebuilds the activity feed.
    if changed || !taskbar::drawn() {
        taskbar::set_badge(notifications::badge_count(s));
    }
    tray::sync(s);
    let splashed = splash::tick(s, tx);
    changed || noticed || ticked || opened || call_changed || reminded || translated || splashed
}

fn main() {
    session::ensure_crypto_provider();
    if let Some(tag) = option_env!("TEAMS_RELEASE_TAG") {
        app_backend::version::set_release_tag(tag);
    }
    // A build that carries the release key refuses any update without a matching signature.
    if let Some(key) = option_env!("TEAMS_RELEASE_PUBLIC_KEY").filter(|key| !key.is_empty())
        && let Err(error) = app_base::release_signature::set_public_keys(key)
    {
        eprintln!("Release public key unusable, updates stay off: {error}");
    }
    if std::env::args().any(|argument| matches!(argument.as_str(), "--help" | "-h")) {
        print!("{}", arguments::HELP);
        return;
    }
    // Rune consumes its snapshot/script options and leaves account options for us.
    let mut arguments = match Arguments::parse(rune::extra_args().iter().cloned()) {
        Ok(arguments) => arguments,
        Err(error) => {
            eprintln!("{error}\nUse --help for available options.");
            std::process::exit(2);
        }
    };
    if arguments.help {
        print!("{}", arguments::HELP);
        return;
    }
    // The registry stores folders, so a relative path must not outlive the working directory.
    if let Some(database) = arguments.database.take() {
        match std::path::absolute(&database) {
            Ok(path) => arguments.database = Some(path),
            Err(error) => {
                eprintln!("Could not resolve {}: {error}", database.display());
                std::process::exit(1);
            }
        }
    }
    if let Ok(value) = std::env::var(app_base::updater::RELAUNCH_ENV) {
        app_base::updater::wait_for_previous_exit(&value);
    }
    // Only a plain launch shares the running instance; an explicit `--database` opens its own.
    let explicit_database = arguments.database.is_some();
    if !arguments.demo && !explicit_database && !rune::single_instance("rusty-teams-rune") {
        // ponytail: the running instance only takes links, so a command relaunches this exe
        // with its link (one short-lived extra process per forwarded command).
        if let Some(command) = &arguments.command
            && let Err(error) = std::env::current_exe().and_then(|exe| {
                std::process::Command::new(exe)
                    .arg(command.link())
                    .env_remove(app_base::updater::RELAUNCH_ENV)
                    .spawn()
            })
        {
            eprintln!("Could not forward {command:?}: {error}");
        }
        return;
    }
    let demo = arguments.demo;
    if !demo {
        let root = accounts::default_root();
        let mut accounts = accounts::Accounts::load(&root);
        if arguments.database.is_none() {
            arguments.database = Some(accounts.current().folder.join(bridge::DATABASE_FILE));
        }
        let directory = arguments
            .database
            .as_deref()
            .map_or_else(|| root.clone(), accounts::account_folder);
        if let Err(error) = std::fs::create_dir_all(&directory) {
            eprintln!("Could not create {}: {error}", directory.display());
            std::process::exit(1);
        }
        app_backend::crash_log::install(directory.join(app_backend::crash_log::CRASH_LOG_FILE));
        app_backend::diagnostics::install(
            directory.join(app_backend::diagnostics::DIAGNOSTICS_FILE),
        );
        // After a sign-out, before the store opens: the account's files and its WebView2 go.
        if let Some(key) = state::sign_out::finish_pending(&directory, || {
            Ok(state::sign_out::WEBVIEW_FOLDERS
                .map(|name| directory.join(name))
                .to_vec())
        }) {
            let _ = SIGN_OUT_NOTICE.set(key);
        }
        if let Err(error) = rune_notify::register(
            &rune_notify::Identity::new("rusty-teams-rune", TITLE)
                .activation(notifications::ACTIVATION_SCHEME),
        ) {
            app_backend::diagnostics::record(format!("Notifications unavailable: {error}"));
        }
        accounts.touch(&directory, chrono::Utc::now().timestamp());
        if let Err(error) = accounts.save(&root) {
            app_backend::diagnostics::record(format!("Could not save the account list: {error}"));
        }
    }
    ARGUMENTS
        .set(arguments)
        .expect("arguments are initialized once");
    if demo {
        App::new(AppSpec {
            poll: Some(demo_poll),
            scenes: &[
                ("calendar", |s: &mut UiState<DemoActions>| {
                    s.screens.screen = screens::Screen::Calendar
                }),
                ("activity", |s: &mut UiState<DemoActions>| {
                    s.screens.screen = screens::Screen::Activity
                }),
                ("call-active", demo_call),
                ("call-sharing", |s: &mut UiState<DemoActions>| {
                    demo_call(s);
                    s.calls.apply_video(vec![(
                        calling::VideoKey::Screen,
                        std::sync::Arc::new(calling::VideoPicture::solid(1280, 720, 75, 55, 45)),
                    )]);
                }),
                ("calls", |s: &mut UiState<DemoActions>| {
                    s.screens.screen = screens::Screen::Calls
                }),
                ("settings", |s: &mut UiState<DemoActions>| {
                    s.screens.screen = screens::Screen::Settings
                }),
            ],
            on_key: Some(shortcuts::on_key::<DemoActions>),
            ..AppSpec::new(TITLE, SIZE, demo_init, demo_view)
        })
        .titlebar(Titlebar::new(view_chrome::TITLE_BAR_HEIGHT))
        .on_window(window_icon::install)
        .run();
        return;
    }
    let mut state = init();
    let prefs = &state.settings.prefs;
    let hidden = app_backend::autostart::StartupSettings {
        auto_start: prefs.auto_start,
        open_in_background: prefs.open_in_background,
    }
    .starts_hidden(ARGUMENTS.get().is_some_and(|arguments| arguments.autostart));
    let call_actions = state.actions.call_window_actions();
    let mut app = App::new(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(shortcuts::on_key::<Bridge>),
        ..AppSpec::new(TITLE, SIZE, init, ui::view::<Bridge>)
    })
    .titlebar(Titlebar::new(view_chrome::TITLE_BAR_HEIGHT))
    .on_window(|window| {
        window_icon::install(window);
        taskbar::remember(window);
    })
    .on_focus(|state, focused, _| {
        state.window_focused = focused;
        if !focused {
            view_composer::stop_typing(state);
        }
    })
    .on_open_url(|state, url, tx| {
        if let Some(click) = rune_notify::click_from_url(url)
            && let Some(update) = notifications::clicked(&click)
        {
            state.apply(update);
        } else if let Some(command) = arguments::Command::from_link(url) {
            command.run(state, tx);
        }
    })
    .on_close(|state, tx| {
        view_composer::persist_draft(state);
        let notify = &state.settings.prefs.notify;
        if !(notify.show_in_tray && notify.close_to_tray) {
            tx.quit();
        }
    })
    .on_quit(|state, _| {
        state.actions.shutdown();
        bridge::PRESENCE.on_exit(std::time::Duration::from_millis(800));
    });
    let call_app = App::new(AppSpec {
        poll: Some(calls::poll::<Bridge>),
        on_key: Some(shortcuts::on_key::<Bridge>),
        ..AppSpec::new(
            "Rusty Teams - Call",
            (1180.0, 760.0),
            init,
            call_window::view::<Bridge>,
        )
    })
    .init(move || {
        let mut state = UiState::new(call_actions);
        state.calls.detached = true;
        state
    })
    .windowless()
    .on_window(window_icon::install)
    .on_close(call_window::closed::<Bridge>);
    let (call_handle, _) = app.window(WindowSpec::from_app("call", call_app).options(
        WindowOptions {
            min_size: Some((560.0, 420.0)),
            ..Default::default()
        },
    ));
    state.call_window = Some(call_window::CallWindow::new(call_handle));
    let has_tray = tray::install(&mut state, app.handle());
    // With the icon turned off it may come back from Settings, so keep running; `on_close` quits.
    let keep_running = has_tray || !state.settings.prefs.notify.show_in_tray;
    let app = app.init(move || state);
    let app = if hidden && has_tray {
        app.windowless()
    } else {
        app
    };
    if keep_running {
        app.keep_running().run()
    } else {
        app.run()
    }
}

/// Demo only: fake actions and sample data, so the view can be looked at without a backend.
struct DemoActions(std::cell::Cell<bool>);

impl Actions for DemoActions {
    fn open(&self, _conversation_id: &str) {
        self.0.set(true);
    }
    fn send(&self, _target: SendTarget, _text: String, _files: Vec<teams_core::FileReference>) {}
}

fn demo_init() -> UiState<DemoActions> {
    use app_backend::ui_locale::{LocalePreference, apply_locale, effective_locale};
    apply_locale(effective_locale(LocalePreference::Auto));
    let store = std::sync::Arc::new(store::Store::open_in_memory().expect("demo store"));
    state::demo::seed(&store);
    let mut app = app_host::Hosted::new(
        store,
        state::app_state::Mode {
            demo: true,
            ..Default::default()
        },
        std::sync::Arc::new(|| {}),
    );
    state::demo::seed_directory(&mut app.state);
    let mut s = UiState::new(DemoActions(Default::default()));
    s.apply(Update::Chats(bridge::chat_rows(
        app.state.sidebar.chats.clone(),
        chrono::Local::now(),
    )));
    s.apply(Update::Teams(bridge::team_rows(
        app.state.sidebar.teams.clone(),
    )));
    let initial = state::demo::first_selection().conversation_id().to_owned();
    s.screens.activity_seen_ms = state::activity::service::seen_locally_ms(&app.state.store);
    s.app = Some(app);
    s.apply(Update::Connection(
        app_backend::backend::ConnectionState::Online,
    ));
    s.status = app_backend::ui_locale::tr("rune.demo_online");
    s.toast.quiet(&s.status);
    s.apply(Update::Calendar {
        week: s.screens.week,
        rows: vec![screens::CalendarRow {
            id: "demo-meeting".into(),
            subject: "Project review".into(),
            start: chrono::Utc::now(),
            end: chrono::Utc::now() + chrono::Duration::minutes(30),
            cancelled: false,
            all_day: false,
            organizer: Some("Ada Example".into()),
            ical_uid: None,
            dial_in: None,
            join_url: None,
            thread_id: Some(initial.clone()),
            response: chatsvc::ResponseType::NotResponded,
        }],
    });
    s.apply(Update::Activity(state::demo::activity_snapshot()));
    ui::open_chat(&mut s, &initial, &mut Tx::default());
    demo_messages(&mut s);
    if let Some(arguments) = ARGUMENTS.get() {
        s.launch_command = arguments.command.clone();
        s.demo_ready_at = arguments
            .demo_sync
            .map(|delay| std::time::Instant::now() + delay);
        s.starting = s.demo_ready_at.is_some();
        s.from_splash = s.starting;
    }
    s
}

fn demo_messages(s: &mut UiState<DemoActions>) {
    s.actions.0.set(false);
    if let (Some(app), Some(id)) = (&s.app, &s.selected)
        && let Ok(records) = app.state.store.messages(id, None, 50)
    {
        s.apply(Update::Messages {
            conversation_id: id.clone(),
            rows: bridge::message_rows(&records, state::demo::DEMO_USER_ID, chrono::Local::now()),
        });
    }
}

#[test]
fn shared_demo_switches_between_seeded_chats() {
    let _locale = app_backend::ui_locale::locale_test_lock();
    let mut s = demo_init();
    assert!(!s.messages.is_empty());
    let other = "demo-chat-atlas".to_owned();
    let mut tx = Tx::default();
    ui::open_chat(&mut s, &other, &mut tx);
    demo_poll(&mut s, 0.0, &mut tx);
    assert_eq!(s.selected.as_ref(), Some(&other));
    assert!(!s.messages.is_empty());
    assert!(!s.actions.0.get());
}

fn demo_poll(s: &mut UiState<DemoActions>, _: f64, tx: &mut Tx) -> bool {
    let mut changed = app_host::frame(s, tx);
    if s.actions.0.get() {
        demo_messages(s);
        changed |= !s.messages.is_empty();
        find::restore_position(s, tx);
    }
    if let Some(at) = s.demo_ready_at {
        if let Some(remaining) = at.checked_duration_since(std::time::Instant::now()) {
            tx.wake_after(remaining);
            return splash::tick(s, tx);
        }
        s.demo_ready_at = None;
        s.starting = false;
        changed = true;
    }
    if let Some(command) = s.launch_command.take() {
        command.run(s, tx);
        return true;
    }
    changed
}

fn demo_view(s: &UiState<DemoActions>, cx: &mut Cx<UiState<DemoActions>>) -> El {
    if s.calls
        .state
        .as_ref()
        .is_some_and(calling::CallState::is_active)
    {
        col()
            .w_full()
            .h_full()
            .child(
                el().w_full()
                    .h(view_chrome::TITLE_BAR_HEIGHT)
                    .fill(avatar::rgb(0x292929)),
            )
            .child(call_window::view(s, cx).grow(1.0).min_h(0.0))
    } else {
        ui::view(s, cx)
    }
}

fn demo_call(s: &mut UiState<DemoActions>) {
    s.calls
        .apply(calling::CallUpdate::State(calling::CallState::Connected {
            since: std::time::Instant::now(),
        }));
    s.calls.apply(calling::CallUpdate::Roster(
        [
            ("ada", "Ada Example"),
            ("linus", "Linus Example"),
            ("grace", "Grace Example"),
        ]
        .into_iter()
        .map(|(mri, name)| calling::RosterEntry {
            mri: mri.into(),
            display_name: name.into(),
            muted: true,
            ..Default::default()
        })
        .collect(),
    ));
    s.calls.apply(calling::CallUpdate::Camera(true));
}
