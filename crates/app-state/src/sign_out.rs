//! Sign out, as in Teams: what goes and when.
//!
//! The session and the account's chats, drafts and settings cannot be removed while the app
//! holds them, so signing out leaves a marker file in the data folder and restarts. The next
//! start removes the account's files before it opens anything, then shows the sign-in as on a
//! first start. The window asks first and removes its sign-in browser profiles itself.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Left in the data folder by a sign-out; the next start removes the account and then this file.
const MARKER_FILE: &str = "sign-out-pending";
/// Account files and folders in the data folder, besides the cache databases. Both contexts are
/// covered: a personal sign-in keeps its images and its `account-context.json` too.
const ACCOUNT_ENTRIES: [&str; 9] = [
    app_base::orgs::ORGS_FILE,
    app_base::account_context::CONTEXT_FILE,
    "account-context.json.tmp",
    "account-context.json.bak",
    app_base::account_context::OS_SSO_REFUSED_FILE,
    "images",
    "images-personal",
    "banners",
    PICTURE_FOLDER,
];
/// Windows browser profiles for work and personal accounts.
pub const WEBVIEW_FOLDERS: [&str; 2] = ["WebView2", "WebView2-personal"];

/// Pictures the image viewer saved to open them in another app.
pub const PICTURE_FOLDER: &str = "opened-pictures";
/// Every org's cache: `cache.sqlite3`, `cache-<tenant id>.sqlite3` and their `-wal`/`-shm`.
const CACHE_PREFIX: &str = "cache";
const CACHE_EXTENSION: &str = ".sqlite3";
/// Start flags that point the app at a session or cache other than the default ones, which a
/// sign-out does not know how to remove.
const CUSTOM_SESSION_FLAGS: [&str; 2] = ["--database", "--endpoint"];
/// Files of the previous process may stay locked a moment after it exits (WebView2 on Windows).
/// One budget for all files, so a locked folder cannot hold the start for long.
const REMOVE_WAIT: Duration = Duration::from_secs(10);
const REMOVE_POLL: Duration = Duration::from_millis(250);
/// The OS keyring may wait on an unlock prompt; the start does not wait longer than this.
const KEYRING_WAIT: Duration = Duration::from_secs(5);
/// A start that cannot finish the sign-out tries again on the next start, at most this often,
/// so a file that never goes does not remove every new sign-in after it.
const MAX_ATTEMPTS: u32 = 3;

/// Why this run cannot sign out, as a text key: the demo, or a session or cache the start
/// flags chose.
pub fn unavailable(
    demo: bool,
    arguments: impl IntoIterator<Item = String>,
) -> Option<&'static str> {
    if demo {
        Some("sign_out.demo")
    } else if custom_session(arguments) {
        Some("sign_out.custom_session")
    } else {
        None
    }
}

fn custom_session(arguments: impl IntoIterator<Item = String>) -> bool {
    arguments
        .into_iter()
        .any(|argument| CUSTOM_SESSION_FLAGS.contains(&argument.as_str()))
}

/// The confirmation's text: what goes away, and that a running call ends.
pub fn confirm_body(in_call: bool) -> String {
    let app = [("app", app_base::APP_NAME)];
    let body = app_base::ui_locale::tr_with("sign_out.body", &app);
    if in_call {
        format!("{body}\n\n{}", app_base::ui_locale::tr("sign_out.in_call"))
    } else {
        body
    }
}

/// Leaves the marker in `data_dir` and starts this app again with `arguments`; the caller quits
/// then. Without the new process nobody would finish the sign-out, and the next manual start
/// would remove the account unasked, so a failed start takes the marker back.
///
/// # Errors
///
/// When the marker cannot be written or the app cannot be started.
pub fn relaunch(data_dir: &Path, arguments: Vec<OsString>) -> std::io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let marker = data_dir.join(MARKER_FILE);
    std::fs::write(&marker, b"")?;
    let spawned = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .args(arguments)
            .env(
                app_base::updater::RELAUNCH_ENV,
                std::process::id().to_string(),
            )
            .spawn()
    });
    if spawned.is_err() {
        let _ = std::fs::remove_file(&marker);
    }
    spawned.map(|_| ())
}

/// Runs at start, before the store opens: after a sign-out, removes the account's files in
/// `data_dir`, and what `prepare` adds (the window's sign-in browser profiles). `prepare` runs
/// first; its errors leave everything for the next start, as a running browser would sign the
/// app back in.
///
/// When something cannot be removed the marker stays, so the next start tries again (up to
/// [`MAX_ATTEMPTS`] starts). Returns the text key of the notice the window shows then.
pub fn finish_pending(
    data_dir: &Path,
    prepare: impl FnOnce() -> Result<Vec<PathBuf>, Vec<String>>,
) -> Option<&'static str> {
    let marker = data_dir.join(MARKER_FILE);
    if !marker.exists() {
        return None;
    }
    let attempt = attempts(&std::fs::read_to_string(&marker).unwrap_or_default()) + 1;
    app_base::diagnostics::record(format!("sign-out: finishing, attempt {attempt}"));
    let mut failed = remove_account(data_dir, prepare);
    let context = data_dir.join(app_base::account_context::CONTEXT_FILE);
    if context.exists() {
        failed.push(format!("{}: still present", context.display()));
    }
    if failed.is_empty() {
        let _ = std::fs::remove_file(&marker);
        // Same prompt as a first start: leftover Work profiles must not adopt Work silently.
        app_base::account_context::clear_and_skip_profile_detection_in(&context);
        app_base::diagnostics::record("sign-out: account removed from this device");
        return None;
    }
    let failed = failed.join("; ");
    if attempt < MAX_ATTEMPTS && std::fs::write(&marker, attempt.to_string()).is_ok() {
        app_base::diagnostics::record(format!("sign-out: tries again on the next start: {failed}"));
        return Some("sign_out.incomplete");
    }
    let _ = std::fs::remove_file(&marker);
    app_base::diagnostics::record(format!("sign-out: given up: {failed}"));
    Some("sign_out.given_up")
}

/// Removes the account's files and the prepared extras. Returns what could not be removed.
fn remove_account(
    data_dir: &Path,
    prepare: impl FnOnce() -> Result<Vec<PathBuf>, Vec<String>>,
) -> Vec<String> {
    let extra = match prepare() {
        Ok(extra) => extra,
        Err(errors) => return errors,
    };
    remove_calendar_credentials(&account_paths(data_dir));
    // Listed after the caches were read: opening one may have left its journal files.
    let mut targets = account_paths(data_dir);
    let context = data_dir.join(app_base::account_context::CONTEXT_FILE);
    if !targets.contains(&context) {
        targets.push(context);
    }
    targets.extend(extra);
    remove_all(&targets, Instant::now() + REMOVE_WAIT)
        .into_iter()
        .map(|(path, error)| format!("{}: {error}", path.display()))
        .collect()
}

fn attempts(marker_text: &str) -> u32 {
    marker_text.trim().parse().unwrap_or(0)
}

/// The account's files and folders in the data folder. Logs, crash reports and caches that
/// are not the account's (sounds, backgrounds) stay.
fn account_paths(data_dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(data_dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_str().is_some_and(is_account_entry))
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    paths
}

fn is_account_entry(name: &str) -> bool {
    ACCOUNT_ENTRIES.contains(&name) || cache_suffix(name).is_some()
}

/// For an org cache file, what follows `.sqlite3`: empty for the database itself.
fn cache_suffix(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(CACHE_PREFIX)?;
    let index = rest.find(CACHE_EXTENSION)?;
    let (org, suffix) = (&rest[..index], &rest[index + CACHE_EXTENSION.len()..]);
    ((org.is_empty() || org.starts_with('-'))
        && matches!(suffix, "" | "-wal" | "-shm" | "-journal"))
    .then_some(suffix)
}

/// Calendar credentials sit in the OS keyring, outside the files, for every org.
fn remove_calendar_credentials(targets: &[PathBuf]) {
    let accounts: Vec<store::CalendarAccounts> = targets
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .and_then(cache_suffix)
                == Some("")
        })
        .filter_map(|path| store::Store::open(path).ok())
        .filter_map(|store| store.meta(store::CALENDAR_ACCOUNTS_KEY).ok().flatten())
        .filter_map(|json| store::CalendarAccounts::from_json(&json).ok())
        .collect();
    if accounts.is_empty() {
        return;
    }
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for accounts in accounts {
            for account in accounts.caldav_accounts {
                if let Err(error) = crate::caldav_credentials::delete_password(&account.id) {
                    app_base::diagnostics::record(format!(
                        "sign-out: CalDAV password not removed: {error}"
                    ));
                }
            }
            for account in accounts.google_accounts {
                if let Err(error) = store::delete_google_refresh_token(&account.id) {
                    app_base::diagnostics::record(format!(
                        "sign-out: Google refresh token not removed: {error}"
                    ));
                }
            }
        }
        let _ = sender.send(());
    });
    if receiver.recv_timeout(KEYRING_WAIT).is_err() {
        app_base::diagnostics::record("sign-out: the keyring did not answer, passwords may stay");
    }
}

/// Removes every path, retrying the ones that fail until `deadline`. Returns what is left.
fn remove_all(targets: &[PathBuf], deadline: Instant) -> Vec<(PathBuf, std::io::Error)> {
    let mut remaining: Vec<PathBuf> = targets.to_vec();
    loop {
        let failed: Vec<(PathBuf, std::io::Error)> = remaining
            .into_iter()
            .filter_map(|path| remove(&path).err().map(|error| (path, error)))
            .collect();
        if failed.is_empty() || Instant::now() >= deadline {
            return failed;
        }
        std::thread::sleep(REMOVE_POLL);
        remaining = failed.into_iter().map(|(path, _)| path).collect();
    }
}

fn remove(path: &Path) -> std::io::Result<()> {
    let result = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) => Err(error),
    };
    match result {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::time::Instant;

    #[cfg(unix)]
    use super::remove_all;
    use super::{
        account_paths, attempts, custom_session, finish_pending, is_account_entry, remove,
    };

    #[test]
    fn counts_the_starts_that_tried() {
        assert_eq!(attempts(""), 0);
        assert_eq!(attempts("2\n"), 2);
        assert_eq!(attempts("junk"), 0);
    }

    #[test]
    fn every_org_cache_and_its_journal_belong_to_the_account() {
        for name in [
            "cache.sqlite3",
            "cache.sqlite3-wal",
            "cache.sqlite3-shm",
            "cache-aaaa-01.sqlite3",
            "cache-aaaa-01.sqlite3-wal",
            "cache-personal.sqlite3",
            "cache-personal.sqlite3-shm",
            "cache-personal-work.sqlite3",
            "orgs.json",
            "account-context.json",
            "account-context.json.tmp",
            "account-context.json.bak",
            "images",
            "images-personal",
            "banners",
            "opened-pictures",
        ] {
            assert!(is_account_entry(name), "{name}");
        }
    }

    #[test]
    fn logs_and_shared_caches_stay() {
        for name in [
            "diagnostics.log",
            "crash.log",
            "native-dumps",
            "call-reports",
            "backgrounds",
            "agent-mcp",
            "cachex.sqlite3",
            "cache.sqlite3.bak",
            "sign-out-pending",
            "cache.opened-pictures",
        ] {
            assert!(!is_account_entry(name), "{name}");
        }
    }

    #[test]
    fn lists_only_the_account_entries_of_the_folder() {
        let root = tempfile::tempdir().unwrap();
        for file in ["cache.sqlite3", "cache.sqlite3-wal", "diagnostics.log"] {
            std::fs::write(root.path().join(file), b"x").unwrap();
        }
        std::fs::create_dir(root.path().join("images")).unwrap();
        let names: Vec<String> = account_paths(root.path())
            .iter()
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["cache.sqlite3", "cache.sqlite3-wal", "images"]);
    }

    #[test]
    fn a_custom_cache_or_session_cannot_sign_out() {
        let arguments = |values: &[&str]| -> Vec<String> {
            values.iter().map(|value| (*value).to_owned()).collect()
        };
        assert!(custom_session(arguments(&[
            "teams",
            "--database",
            "/tmp/x"
        ])));
        assert!(custom_session(arguments(&["teams", "--endpoint", "x"])));
        assert!(!custom_session(arguments(&["teams", "--channels-tab"])));
    }

    #[test]
    fn removes_folders_and_files_and_ignores_missing_ones() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("profile");
        std::fs::create_dir_all(folder.join("Default")).unwrap();
        std::fs::write(folder.join("Default/Cookies"), b"x").unwrap();
        let file = root.path().join("orgs.json");
        std::fs::write(&file, b"{}").unwrap();
        remove(&folder).unwrap();
        remove(&file).unwrap();
        remove(&root.path().join("missing")).unwrap();
        assert!(!folder.exists() && !file.exists());
    }

    #[cfg(unix)]
    #[test]
    fn reports_what_could_not_be_removed() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = tempfile::tempdir().unwrap();
        let locked = root.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        let inside = locked.join("cache.sqlite3");
        std::fs::write(&inside, b"x").unwrap();
        let free = root.path().join("orgs.json");
        std::fs::write(&free, b"{}").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        let left = remove_all(&[inside.clone(), free.clone()], Instant::now());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(!free.exists());
        let left: Vec<_> = left.into_iter().map(|(path, _)| path).collect();
        assert_eq!(left, [inside]);
    }

    #[test]
    fn a_pending_sign_out_removes_the_account_and_the_extras_then_the_marker() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path();
        assert_eq!(finish_pending(data, || unreachable!("no marker")), None);
        for file in ["cache.sqlite3", "diagnostics.log", "sign-out-pending"] {
            std::fs::write(data.join(file), b"").unwrap();
        }
        let profiles = super::WEBVIEW_FOLDERS.map(|name| data.join(name));
        for profile in &profiles {
            std::fs::create_dir(profile).unwrap();
        }
        assert_eq!(finish_pending(data, || Ok(profiles.to_vec())), None);
        assert!(!data.join("cache.sqlite3").exists());
        assert!(profiles.iter().all(|profile| !profile.exists()));
        assert!(!data.join("sign-out-pending").exists());
        assert!(data.join("diagnostics.log").exists(), "logs stay");
    }

    #[test]
    fn a_browser_that_does_not_stop_leaves_everything_for_the_next_start() {
        let root = tempfile::tempdir().unwrap();
        let data = root.path();
        std::fs::write(data.join("cache.sqlite3"), b"").unwrap();
        std::fs::write(data.join("sign-out-pending"), b"").unwrap();
        let notice = finish_pending(data, || Err(vec!["still running".into()]));
        assert_eq!(notice, Some("sign_out.incomplete"));
        assert!(data.join("cache.sqlite3").exists());
        assert_eq!(
            std::fs::read_to_string(data.join("sign-out-pending")).unwrap(),
            "1"
        );
    }
}
