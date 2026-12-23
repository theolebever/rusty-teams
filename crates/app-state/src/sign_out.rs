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
/// Count-only, so an older build that parses the whole file as an integer still retries a full
/// wipe instead of treating leftover profile paths as attempt zero.
const MARKER_FILE: &str = "sign-out-pending";
/// Leftover Flatpak/snap profile paths still to stop and erase. Older builds ignore this file.
const LEFTOVER_FILE: &str = "sign-out-pending-profiles";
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

/// What the window's browser step adds to a wipe: the profiles to erase, and the ones a browser
/// still holds, which stay for the next start.
#[derive(Default)]
pub struct Profiles {
    pub erase: Vec<PathBuf>,
    pub held: Vec<(PathBuf, String)>,
}

/// The [`Profiles`] of a Windows app: its WebView2 folders, which no browser holds at start.
pub fn webview_profiles(data_dir: &Path, retry: Option<&[PathBuf]>) -> Profiles {
    Profiles {
        erase: retry.map_or_else(
            || WEBVIEW_FOLDERS.map(|name| data_dir.join(name)).to_vec(),
            <[PathBuf]>::to_vec,
        ),
        held: Vec::new(),
    }
}

/// Runs at start, before the store opens: after a sign-out, removes the account's files in
/// `data_dir`, and what `prepare` adds (the window's sign-in browser profiles). `prepare` gets
/// `None` for a full wipe, or the leftover profiles of an earlier start to retry alone. Its
/// errors leave everything for the next start, as a running browser would sign the app back in.
///
/// Account-file retries stay in the count-only marker. Leftover profiles stay in a sidecar, so
/// an older build cannot replay them as a full wipe. Returns the text key of the notice the
/// window shows then.
pub fn finish_pending(
    data_dir: &Path,
    prepare: impl FnOnce(Option<&[PathBuf]>) -> Result<Profiles, Vec<String>>,
) -> Option<&'static str> {
    let marker = Some(data_dir.join(MARKER_FILE)).filter(|path| path.exists());
    let leftover_file = Some(data_dir.join(LEFTOVER_FILE)).filter(|path| path.exists());
    if marker.is_none() && leftover_file.is_none() {
        return None;
    }
    let marker_text = marker
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let (leftover_text, leftover_read_error) =
        match leftover_file.as_ref().map(std::fs::read_to_string) {
            Some(Ok(text)) => (text, None),
            Some(Err(error)) => (String::new(), Some(error.to_string())),
            None => (String::new(), None),
        };
    let parsed = parse_marker(&marker_text);
    let leftover = leftover_profiles(&leftover_text, &parsed.remaining, data_dir);
    let attempt = parsed.attempts.max(parse_marker(&leftover_text).attempts) + 1;
    app_base::diagnostics::record(format!("sign-out: finishing, attempt {attempt}"));
    let successor = later_sign_in(marker.is_some(), data_dir);

    if leftover_file.is_some() && leftover.is_empty() && marker.is_none() {
        let failed =
            leftover_read_error.unwrap_or_else(|| "leftover profile list unreadable".to_owned());
        app_base::diagnostics::record(format!("sign-out: {failed}"));
        if attempt < MAX_ATTEMPTS {
            return Some("sign_out.incomplete");
        }
        let _ = std::fs::remove_file(data_dir.join(LEFTOVER_FILE));
        return Some("sign_out.given_up");
    }

    let mut errors = Vec::new();
    let mut remaining = Vec::new();
    let mut aborted = false;
    if successor {
        app_base::diagnostics::record(
            "sign-out: leftover profiles skipped, a later sign-in is using this account",
        );
    } else {
        let retry = marker.is_none().then_some(leftover.as_slice());
        match prepare(retry) {
            Ok(profiles) => (errors, remaining) = wipe(data_dir, marker.is_some(), profiles),
            Err(stopped) => {
                errors = stopped;
                aborted = true;
            }
        }
    }
    let context = data_dir.join(app_base::account_context::CONTEXT_FILE);
    if !aborted
        && !successor
        && parsed.remaining.is_empty()
        && leftover.is_empty()
        && context.exists()
    {
        errors.push(format!("{}: still present", context.display()));
        if !remaining.contains(&context) {
            remaining.push(context.clone());
        }
    }

    let (account_remaining, mut leftover_remaining) = split_outside_data_dir(remaining, data_dir);
    if aborted {
        leftover_remaining.extend(leftover);
        leftover_remaining.sort();
        leftover_remaining.dedup();
    }
    let needs_account_retry = !successor && (aborted || !account_remaining.is_empty());
    let needs_leftover_retry = !successor && !leftover_remaining.is_empty();

    if !needs_account_retry && !needs_leftover_retry {
        let _ = std::fs::remove_file(data_dir.join(LEFTOVER_FILE));
        if let Some(path) = &marker {
            let _ = std::fs::remove_file(path);
        }
        if !successor {
            app_base::account_context::clear_and_skip_profile_detection_in(&context);
            app_base::diagnostics::record("sign-out: account removed from this device");
        }
        return None;
    }

    let failed = errors.join("; ");
    if attempt < MAX_ATTEMPTS {
        if !write_leftover(data_dir, attempt, &leftover_remaining) {
            app_base::diagnostics::record(format!(
                "sign-out: leftover list not saved, marker kept: {failed}"
            ));
            return Some("sign_out.incomplete");
        }
        let marker_ok = match &marker {
            Some(path) if needs_account_retry => std::fs::write(path, attempt.to_string()).is_ok(),
            Some(path) => {
                let _ = std::fs::remove_file(path);
                true
            }
            None => true,
        };
        if marker_ok {
            app_base::diagnostics::record(format!(
                "sign-out: tries again on the next start: {failed}"
            ));
            return Some("sign_out.incomplete");
        }
    }
    let _ = std::fs::remove_file(data_dir.join(LEFTOVER_FILE));
    if let Some(path) = &marker {
        let _ = std::fs::remove_file(path);
    }
    app_base::diagnostics::record(format!("sign-out: given up: {failed}"));
    Some("sign_out.given_up")
}

/// Removes the account's files (when `full`) and the profiles to erase, except the ones a
/// browser holds. Returns the errors and the paths the next start must retry.
fn wipe(data_dir: &Path, full: bool, profiles: Profiles) -> (Vec<String>, Vec<PathBuf>) {
    let Profiles { mut erase, held } = profiles;
    erase.retain(|path| !held.iter().any(|(held, _)| held == path));
    let mut targets = Vec::new();
    if full {
        remove_calendar_credentials(&account_paths(data_dir));
        // Listed after the caches were read: opening one may have left its journal files.
        targets = account_paths(data_dir);
        let context = data_dir.join(app_base::account_context::CONTEXT_FILE);
        if !targets.contains(&context) {
            targets.push(context);
        }
    } else {
        remove_calendar_credentials(&erase);
    }
    targets.extend(erase);
    let mut errors = Vec::new();
    let mut remaining = Vec::new();
    for (path, error) in held {
        errors.push(format!(
            "leftover profile browser still running ({}): {error}",
            path.display()
        ));
        if path.exists() {
            remaining.push(path);
        }
    }
    for (path, error) in remove_all(&targets, Instant::now() + REMOVE_WAIT) {
        errors.push(format!("{}: {error}", path.display()));
        remaining.push(path);
    }
    (errors, remaining)
}

/// First line is the attempt count; further lines are absolute paths still to remove (older
/// builds wrote them into the marker).
struct ParsedMarker {
    attempts: u32,
    remaining: Vec<PathBuf>,
}

fn parse_marker(marker_text: &str) -> ParsedMarker {
    let mut lines = marker_text.lines();
    let first = lines.next().unwrap_or("").trim();
    let attempts = if first.is_empty() {
        0
    } else {
        first.parse().unwrap_or(0)
    };
    let remaining = if first.is_empty() || first.parse::<u32>().is_ok() {
        lines
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect()
    } else {
        Vec::new()
    };
    ParsedMarker {
        attempts,
        remaining,
    }
}

fn format_marker(attempts: u32, remaining: &[PathBuf]) -> String {
    let mut text = attempts.to_string();
    for path in remaining {
        text.push('\n');
        text.push_str(&path.to_string_lossy());
    }
    text
}

fn leftover_profiles(
    leftover_text: &str,
    marker_remaining: &[PathBuf],
    data_dir: &Path,
) -> Vec<PathBuf> {
    let mut paths = parse_marker(leftover_text).remaining;
    paths.extend(
        marker_remaining
            .iter()
            .filter(|path| !path.starts_with(data_dir))
            .cloned(),
    );
    paths.sort();
    paths.dedup();
    paths
}

fn split_outside_data_dir(
    remaining: Vec<PathBuf>,
    data_dir: &Path,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    remaining
        .into_iter()
        .partition(|path| path.starts_with(data_dir))
}

/// With the marker still there the saved context is the one of the account to remove.
fn later_sign_in(account_pending: bool, data_dir: &Path) -> bool {
    !account_pending && successor_session_present(data_dir)
}

fn successor_session_present(data_dir: &Path) -> bool {
    data_dir
        .join(app_base::account_context::CONTEXT_FILE)
        .exists()
}

fn write_leftover(data_dir: &Path, attempts: u32, remaining: &[PathBuf]) -> bool {
    let path = data_dir.join(LEFTOVER_FILE);
    if remaining.is_empty() {
        let _ = std::fs::remove_file(&path);
        return true;
    }
    std::fs::write(&path, format_marker(attempts, remaining)).is_ok()
}

#[cfg(test)]
fn attempts(marker_text: &str) -> u32 {
    parse_marker(marker_text).attempts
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
        Profiles, account_paths, attempts, custom_session, finish_pending, is_account_entry,
        leftover_profiles, parse_marker, remove, split_outside_data_dir, successor_session_present,
    };
    use std::path::PathBuf;

    #[test]
    fn counts_the_starts_that_tried() {
        assert_eq!(attempts(""), 0);
        assert_eq!(attempts("2\n"), 2);
        assert_eq!(attempts("junk"), 0);
    }

    #[test]
    fn an_empty_or_count_only_marker_means_a_full_wipe() {
        let empty = parse_marker("");
        assert_eq!(empty.attempts, 0);
        assert!(empty.remaining.is_empty());
        let count = parse_marker("2\n");
        assert_eq!(count.attempts, 2);
        assert!(count.remaining.is_empty());
    }

    #[test]
    fn leftover_profiles_stay_out_of_the_count_only_marker() {
        let data_dir = PathBuf::from("/home/joe/.local/share/RustyTeams");
        let profile = PathBuf::from("/home/joe/snap/firefox/common/rusty-teams-firefox");
        let cache = data_dir.join("cache.sqlite3");
        let (account, leftover) =
            split_outside_data_dir(vec![cache.clone(), profile.clone()], &data_dir);
        assert_eq!(account, [cache]);
        assert_eq!(leftover, [profile.clone()]);
        let from_sidecar =
            leftover_profiles(&format!("1\n{}\n", profile.display()), &[], &data_dir);
        assert_eq!(from_sidecar, [profile.clone()]);
        let from_old_marker = leftover_profiles("", &[profile.clone()], &data_dir);
        assert_eq!(from_old_marker, [profile]);
    }

    #[test]
    fn a_saved_account_context_counts_as_a_successor_session() {
        let root = tempfile::tempdir().unwrap();
        assert!(!successor_session_present(root.path()));
        std::fs::write(root.path().join("cache.sqlite3"), b"x").unwrap();
        assert!(!successor_session_present(root.path()));
        std::fs::write(root.path().join("account-context.json"), b"{}").unwrap();
        assert!(successor_session_present(root.path()));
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
            "sign-out-pending-profiles",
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
        assert_eq!(finish_pending(data, |_| unreachable!("no marker")), None);
        for file in [
            "cache.sqlite3",
            "account-context.json",
            "diagnostics.log",
            "sign-out-pending",
        ] {
            std::fs::write(data.join(file), b"").unwrap();
        }
        let profiles = super::WEBVIEW_FOLDERS.map(|name| data.join(name));
        for profile in &profiles {
            std::fs::create_dir(profile).unwrap();
        }
        assert_eq!(
            finish_pending(data, |_| Ok(Profiles {
                erase: profiles.to_vec(),
                held: Vec::new()
            })),
            None
        );
        assert!(!data.join("cache.sqlite3").exists());
        assert!(!data.join("account-context.json").exists());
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
        let notice = finish_pending(data, |_| Err(vec!["still running".into()]));
        assert_eq!(notice, Some("sign_out.incomplete"));
        assert!(data.join("cache.sqlite3").exists());
        assert_eq!(
            std::fs::read_to_string(data.join("sign-out-pending")).unwrap(),
            "1"
        );
    }
}
