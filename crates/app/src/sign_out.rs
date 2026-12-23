//! Sign out from the account menu, as in Teams. What goes and when is `state::sign_out`; this
//! file asks first, hangs up a running call, and removes the sign-in browser profiles.
//!
//! The session lives in the sign-in browser profile (ADR 0003). During a call the app hangs up
//! first, like quitting does.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use app_base::ui_locale::tr;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::*;
use store::account::Account;

use crate::app_state::AppState;

/// How long a sign-out waits for the call to end before it restarts anyway.
const HANG_UP_WAIT: Duration = Duration::from_secs(3);
const HANG_UP_POLL: Duration = Duration::from_millis(100);
/// The browser gets this long to close by itself before it is killed.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const BROWSER_CLOSE_WAIT: Duration = Duration::from_secs(4);
/// Close, kill, wait for the port and the profile lock: the whole stop.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const BROWSER_STOP_WAIT: Duration = Duration::from_secs(15);

/// Asks before signing out; the dialog says what goes away and that a call ends.
pub fn confirm(state: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    if let Some(key) = state::sign_out::unavailable(state.read(cx).mode.demo, std::env::args()) {
        state.update(cx, |state, cx| state.raise_notice(tr(key), None, cx));
        return;
    }
    let state = crate::loaded_orgs::call_or_shown(cx).unwrap_or_else(|| state.clone());
    let description = state::sign_out::confirm_body(state.read(cx).in_call());
    window.open_alert_dialog(cx, move |alert, _, _| {
        let state = state.clone();
        let cancel = Button::new("sign-out-cancel")
            .label(tr("common.cancel"))
            .on_click(|_, window, cx| window.close_dialog(cx));
        let sign_out = Button::new("sign-out-confirm")
            .label(tr("status_menu.sign_out"))
            .danger()
            .on_click(move |_, window, cx| {
                window.close_dialog(cx);
                start(state.clone(), cx);
            });
        alert
            .title(tr("sign_out.title"))
            .description(description.clone())
            .footer(DialogFooter::new().child(cancel).child(sign_out))
            .on_ok(|_, _, _| false)
    });
}

/// Hangs up a running call and waits for it to end, then restarts into the sign-out.
fn start(state: Entity<AppState>, cx: &mut App) {
    if !state.read(cx).in_call() {
        restart(&state, cx);
        return;
    }
    state.update(cx, |state, cx| state.hang_up_all(cx));
    let started = Instant::now();
    cx.spawn(async move |cx| {
        loop {
            let waiting = cx.update(|cx| {
                let state = state.read(cx);
                state.in_call() || state.call_reports_awaiting_diagnostics()
            });
            if !waiting || started.elapsed() >= HANG_UP_WAIT {
                break;
            }
            cx.background_executor().timer(HANG_UP_POLL).await;
        }
        cx.update(|cx| restart(&state, cx));
    })
    .detach();
}

fn restart(state: &Entity<AppState>, cx: &mut App) {
    let result = state
        .read(cx)
        .account
        .data_local_dir()
        .ok_or_else(|| std::io::Error::other("no data folder"))
        .and_then(|folder| {
            state::sign_out::relaunch(&folder, app_base::start_flags::current_restart_arguments())
        });
    match result {
        Ok(()) => cx.quit(),
        Err(error) => {
            app_base::diagnostics::record(format!("sign-out: restart failed: {error}"));
            let text = tr("notice.generic_detail").replace("%{detail}", &error.to_string());
            state.update(cx, |state, cx| state.raise_notice(text, None, cx));
        }
    }
}

/// Runs at start, before the store, the orgs and the sign-in browser open: after a sign-out,
/// removes the session and the account's files of both contexts. Linux and macOS find their
/// sign-in browser profiles themselves, Windows the WebView2 folders. Returns the text key of
/// the notice the window shows when something stayed.
pub fn finish_pending(account: &Account) -> Option<&'static str> {
    let data_dir = account.data_local_dir()?;
    state::sign_out::finish_pending(&data_dir, |retry| {
        sign_in_profiles(account, &data_dir, retry)
    })
}

/// The sign-in browser profiles to remove, once their browser stopped. `retry` lists the
/// leftover profiles of an earlier start: only those are stopped and removed then.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn sign_in_profiles(
    account: &Account,
    _data_dir: &Path,
    retry: Option<&[PathBuf]>,
) -> Result<state::sign_out::Profiles, Vec<String>> {
    if let Some(paths) = retry {
        return Ok(stop_holders_of(paths));
    }
    let running = stop_sign_in_browsers(account);
    if !running.is_empty() {
        // A running browser keeps the old session and signs the app back in, so removing
        // the caches now would only lose them again: leave everything for the next start.
        return Err(running
            .into_iter()
            .map(|error| format!("sign-in browser still running: {error}"))
            .collect());
    }
    Ok(state::sign_out::Profiles {
        erase: browser_profiles(account),
        held: stop_leftover_profile_browsers(account),
    })
}

#[cfg(windows)]
fn sign_in_profiles(
    _: &Account,
    data_dir: &Path,
    retry: Option<&[PathBuf]>,
) -> Result<state::sign_out::Profiles, Vec<String>> {
    Ok(state::sign_out::webview_profiles(data_dir, retry))
}

/// Stops the browsers still holding the given leftover profiles. Returns the paths to erase,
/// which keeps the held ones so the caller can report them.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn stop_holders_of(paths: &[PathBuf]) -> state::sign_out::Profiles {
    let platform = browser::Platform::detect();
    let mut held = Vec::new();
    for path in paths {
        if !path.is_dir() {
            continue;
        }
        if let Err(error) = browser::stop_browsers_holding(platform, &path.to_string_lossy()) {
            held.push((path.clone(), error.to_string()));
        }
    }
    state::sign_out::Profiles {
        erase: paths.to_vec(),
        held,
    }
}

/// The managed sign-in browser profiles of both contexts (Chromium and Firefox), their mode
/// files and the MCAS marker of the old tenant. A Flatpak or snap browser's profiles are in
/// its own data folder unless the app runs as a Flatpak too; every known one is cleared, since
/// the user may have switched browsers.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn browser_profiles(account: &Account) -> Vec<PathBuf> {
    use app_base::account_context::TeamsContext;
    let Some(config) = crate::linux_browser::account_browser_config(account, TeamsContext::Work)
    else {
        return Vec::new();
    };
    let Some(parent) = config.mode_file.parent() else {
        return Vec::new();
    };
    let mut extra_folders = directories::BaseDirs::new()
        .map(|base| {
            let mut folders = browser::flatpak_profile_folders(base.home_dir());
            folders.extend(browser::snap_profile_folders(base.home_dir()));
            folders
        })
        .unwrap_or_default();
    // Always erase the profile folder the current Work/Personal selection would open, even when
    // `~/snap` cannot be listed and that snap name is outside the fixed inventory.
    for context in [TeamsContext::Work, TeamsContext::Personal] {
        let Some(config) = crate::linux_browser::account_browser_config(account, context) else {
            continue;
        };
        let Some(profile_parent) = Path::new(&config.profile).parent() else {
            continue;
        };
        if profile_parent != parent
            && !extra_folders
                .iter()
                .any(|folder| folder.as_path() == profile_parent)
        {
            extra_folders.push(profile_parent.to_path_buf());
        }
    }
    profile_paths(account, parent, &extra_folders)
}

/// Stops a browser still holding a Flatpak or snap profile that the current selection no longer
/// names. Returns each profile that stayed alive so sign-out can skip deleting it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn stop_leftover_profile_browsers(account: &Account) -> Vec<(PathBuf, String)> {
    use app_base::account_context::TeamsContext;
    let Some(base) = directories::BaseDirs::new() else {
        return Vec::new();
    };
    let mut folders = browser::flatpak_profile_folders(base.home_dir());
    folders.extend(browser::snap_profile_folders(base.home_dir()));
    let platform = browser::Platform::detect();
    let names = [
        TeamsContext::Work.firefox_profile_name(),
        TeamsContext::Personal.firefox_profile_name(),
        TeamsContext::Work.chrome_profile_name(),
        TeamsContext::Personal.chrome_profile_name(),
    ];
    let mut held = Vec::new();
    for folder in folders {
        for name in names {
            let path = folder.join(account.scoped(name).into_owned());
            if !path.is_dir() {
                continue;
            }
            if let Err(error) = browser::stop_browsers_holding(platform, &path.to_string_lossy()) {
                held.push((path, error.to_string()));
            }
        }
    }
    held
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn profile_paths(account: &Account, parent: &Path, flatpak_folders: &[PathBuf]) -> Vec<PathBuf> {
    use app_base::account_context::TeamsContext;
    [
        TeamsContext::Work.chrome_profile_name(),
        TeamsContext::Work.firefox_profile_name(),
        TeamsContext::Personal.chrome_profile_name(),
        TeamsContext::Personal.firefox_profile_name(),
    ]
    .into_iter()
    .map(|name| account.scoped(name).into_owned())
    .flat_map(|name| {
        let mut paths = vec![
            parent.join(&name),
            parent.join(format!("{name}.mode")),
            parent.join(format!("{name}.mcas")),
        ];
        paths.extend(flatpak_folders.iter().map(|folder| folder.join(&name)));
        paths
    })
    .collect()
}

/// The previous process stops its browser when it quits. A browser still running on the
/// profile would keep the old session in memory and write it back, so it is stopped first,
/// and killed when it does not close.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn stop_sign_in_browsers(account: &Account) -> Vec<String> {
    use app_base::account_context::TeamsContext;
    let mut errors = Vec::new();
    for context in [TeamsContext::Work, TeamsContext::Personal] {
        let Some(config) = crate::linux_browser::account_browser_config(account, context) else {
            continue;
        };
        let launcher = std::sync::Arc::new(browser::SystemLauncher::new(config.clone()));
        let timeouts = browser::Timeouts {
            stop: BROWSER_CLOSE_WAIT,
            ..browser::Timeouts::default()
        };
        let browser = browser::Browser::with_launcher(config, launcher, timeouts);
        let result = app_base::runtime::handle().block_on(async move {
            match tokio::time::timeout(BROWSER_STOP_WAIT, browser.stop_or_kill()).await {
                Ok(result) => result.map_err(|error| error.to_string()),
                Err(_) => Err("timed out".to_owned()),
            }
        });
        if let Err(error) = result {
            errors.push(error);
        }
    }
    errors
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    #[test]
    fn both_contexts_go_with_their_browser_profiles_and_mode_and_tenant_files() {
        let names: Vec<String> = super::profile_paths(
            &store::account::Account::default(),
            std::path::Path::new("/data"),
            &[],
        )
        .iter()
        .map(|path| path.display().to_string())
        .collect();
        let mut expected = Vec::new();
        for name in [
            "rusty-teams-chrome",
            "rusty-teams-firefox",
            "rusty-teams-chrome-personal",
            "rusty-teams-firefox-personal",
        ] {
            expected.extend([
                format!("/data/{name}"),
                format!("/data/{name}.mode"),
                format!("/data/{name}.mcas"),
            ]);
        }
        assert_eq!(names, expected);
    }

    #[test]
    fn snap_browser_profiles_go_too() {
        let folders = browser::snap_profile_folders(std::path::Path::new("/home/joe"));
        let paths = super::profile_paths(
            &store::account::Account::default(),
            std::path::Path::new("/data"),
            &folders,
        );
        for profile in [
            "/home/joe/snap/firefox/common/rusty-teams-firefox",
            "/home/joe/snap/firefox/common/rusty-teams-firefox-personal",
        ] {
            assert!(
                paths.contains(&std::path::PathBuf::from(profile)),
                "{profile} is not removed"
            );
        }
        assert!(
            !paths
                .iter()
                .any(|path| path.starts_with("/home/joe/snap") && path.extension().is_some()),
            "mode and MCAS files stay next to the host profiles"
        );
    }

    #[test]
    fn flatpak_browser_profiles_go_too() {
        let folders = browser::flatpak_profile_folders(std::path::Path::new("/home/joe"));
        let paths = super::profile_paths(
            &store::account::Account::default(),
            std::path::Path::new("/data"),
            &folders,
        );
        for profile in [
            "/home/joe/.var/app/org.chromium.Chromium/data/rusty-teams-chrome",
            "/home/joe/.var/app/org.mozilla.firefox/data/rusty-teams-firefox",
            "/home/joe/.var/app/org.mozilla.firefox/data/rusty-teams-firefox-personal",
        ] {
            assert!(
                paths.contains(&std::path::PathBuf::from(profile)),
                "{profile} is not removed"
            );
        }
        assert!(
            !paths
                .iter()
                .any(|path| path.starts_with("/home/joe/.var") && path.extension().is_some()),
            "mode and MCAS files stay next to the host profiles"
        );
    }
}
