//! Hosts the shared `state::AppState` on Rune's UI thread, as GPUI hosts it in an entity.
//!
//! `AppState` reaches its host through `state::host::Host`: tasks it spawns, jobs those tasks
//! post back, timers and blocking work. Rune has no executor of its own, so the tasks run here,
//! polled each frame by [`Hosted::pump`]; their wakers ask Rune for the next frame.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::task::{Context, Poll, Wake};
use std::time::Duration;

use app_backend::backend::BackendEvent;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use state::app_state::{AppEvent, AppState, CalendarRequest, Mode};
use state::host::{Host, Job, LocalTask, StateHandle, TaskHost};
use store::Store;

/// Rounds of jobs and task polls per frame before the frame goes on drawing.
const MAX_ROUNDS: usize = 64;

pub type WakeFn = Arc<dyn Fn() + Send + Sync>;

/// What the state asks of the window; only a frame's `Tx` can do it.
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    OpenUrl(String),
    Copy(String),
    Quit,
}

/// The state and what its tasks share with it.
pub struct Hosted {
    pub state: AppState,
    inner: Rc<Inner>,
}

struct Inner {
    jobs: RefCell<VecDeque<Job>>,
    tasks: RefCell<FuturesUnordered<LocalTask>>,
    /// Spawned while `tasks` is being polled; joined at the next round.
    spawned: RefCell<Vec<LocalTask>>,
    events: RefCell<Vec<AppEvent>>,
    effects: RefCell<Vec<Effect>>,
    dirty: Cell<bool>,
    wake: WakeFn,
}

impl Hosted {
    pub fn new(store: Arc<Store>, mode: Mode, wake: WakeFn) -> Self {
        Self {
            state: AppState::new(store, mode),
            inner: Rc::new(Inner {
                jobs: RefCell::default(),
                tasks: RefCell::default(),
                spawned: RefCell::default(),
                events: RefCell::default(),
                effects: RefCell::default(),
                dirty: Cell::new(false),
                wake,
            }),
        }
    }

    /// Hands one backend event to the state, as GPUI's `SessionEvents::forward` does.
    pub fn apply(&mut self, event: BackendEvent) {
        let mut host = RuneHost(&self.inner);
        self.state.apply(event, &mut host);
    }

    /// Runs `f` with the state and a host, for calls into `AppState` methods.
    pub fn update<R>(&mut self, f: impl FnOnce(&mut AppState, &mut dyn Host) -> R) -> R {
        let mut host = RuneHost(&self.inner);
        f(&mut self.state, &mut host)
    }

    /// Runs posted jobs and polls spawned tasks until both are quiet. True when the state
    /// changed (`notify` or an event) since the last call.
    pub fn pump(&mut self) -> bool {
        let waker = Arc::new(FrameWaker(self.inner.wake.clone())).into();
        let mut cx = Context::from_waker(&waker);
        for _ in 0..MAX_ROUNDS {
            let spawned = std::mem::take(&mut *self.inner.spawned.borrow_mut());
            let had_spawned = !spawned.is_empty();
            self.inner.tasks.borrow_mut().extend(spawned);
            while let Poll::Ready(Some(())) = self.inner.tasks.borrow_mut().poll_next_unpin(&mut cx)
            {
            }
            let jobs = std::mem::take(&mut *self.inner.jobs.borrow_mut());
            if jobs.is_empty() && !had_spawned {
                break;
            }
            for job in jobs {
                let mut host = RuneHost(&self.inner);
                job(&mut self.state, &mut host);
            }
        }
        if !self.inner.jobs.borrow().is_empty() || !self.inner.spawned.borrow().is_empty() {
            (self.inner.wake)();
        }
        self.inner.dirty.replace(false)
    }

    /// Events the state emitted since the last call.
    pub fn take_events(&mut self) -> Vec<AppEvent> {
        std::mem::take(&mut *self.inner.events.borrow_mut())
    }

    /// Links to open, text to copy and quit requests since the last call.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut *self.inner.effects.borrow_mut())
    }
}

/// Hosts `AppState` for the real backend, with Rune's `--read-only`. It owns the writes it makes
/// by itself, such as resending the stored outbox at engine start; it skips the rows Rune
/// claimed for its own sends (`claimed_outbox`).
pub fn attach<A: crate::types::Actions>(s: &mut crate::ui::UiState<A>, wake: WakeFn) {
    let Some(store) = s.actions.store() else {
        return;
    };
    let mode = Mode {
        read_only: s.read_only,
        ..Mode::default()
    };
    let mut hosted = Hosted::new(store, mode, wake);
    hosted.state.account = store::account::process().clone();
    // Each Rune account has its own cache and there is no personal mode, so a refused personal
    // account keeps its banner: a handoff would relaunch into the same refusal.
    hosted.state.database = s
        .actions
        .current_folder()
        .map(|folder| folder.join(crate::bridge::DATABASE_FILE));
    hosted.state.apply_regional_format();
    s.screens.week = crate::screens::calendar_week_start(s.screens.calendar_date);
    if let Some(claimed) = s.actions.claimed_outbox() {
        hosted.state.outbox_compose = claimed;
    }
    s.screens.activity_seen_ms = state::activity::service::seen_locally_ms(&hosted.state.store);
    s.app = Some(hosted);
}

/// One frame of the hosted state: new backend events, then its tasks and jobs, then what it
/// asked of the window. True when it changed.
pub fn frame<A: crate::types::Actions>(s: &mut crate::ui::UiState<A>, tx: &mut rune::Tx) -> bool {
    let events = s.actions.backend_events();
    let Some(app) = s.app.as_mut() else {
        return false;
    };
    for event in events {
        let kind = event.kind();
        let started = std::time::Instant::now();
        app.apply(event);
        app_backend::diagnostics::record_if_slow(&kind, started.elapsed());
    }
    let changed = app.pump();
    // ponytail: few events are read yet; each migrated screen takes its own.
    let mut outbox_changed = false;
    for event in app.take_events() {
        match event {
            AppEvent::Outbox(_) => outbox_changed = true,
            AppEvent::Calendar(CalendarRequest::Session) => {
                app.update(|state, cx| state.load_mailbox_locale(cx));
            }
            _ => {}
        }
    }
    for effect in app.take_effects() {
        match effect {
            Effect::OpenUrl(url) => {
                if let Err(error) = tx.open_url(&url) {
                    app_backend::diagnostics::record(format!("Rune: link not opened: {error}"));
                }
            }
            Effect::Copy(text) => tx.copy(text),
            Effect::Quit => tx.quit(),
        }
    }
    // The state's resend settled rows Rune lists; Rune's own sends republish themselves.
    if outbox_changed
        && let Some(store) = s.actions.store()
        && let Ok(rows) = crate::outbox::rows(&store)
    {
        s.outbox = rows;
    }
    changed || outbox_changed
}

struct RuneHost<'a>(&'a Rc<Inner>);

impl Host for RuneHost<'_> {
    fn notify(&mut self) {
        self.0.dirty.set(true);
    }

    fn emit(&mut self, event: AppEvent) {
        self.0.events.borrow_mut().push(event);
        self.0.dirty.set(true);
    }

    fn spawn(&mut self, task: LocalTask) {
        self.0.spawned.borrow_mut().push(task);
        (self.0.wake)();
    }

    fn handle(&mut self) -> StateHandle {
        StateHandle::new(RuneTasks(Rc::downgrade(self.0)))
    }

    fn open_url(&mut self, url: &str) {
        self.effect(Effect::OpenUrl(url.to_owned()));
    }

    fn write_clipboard(&mut self, text: String) {
        self.effect(Effect::Copy(text));
    }

    fn quit(&mut self) {
        self.effect(Effect::Quit);
    }
}

impl RuneHost<'_> {
    fn effect(&mut self, effect: Effect) {
        self.0.effects.borrow_mut().push(effect);
        (self.0.wake)();
    }
}

struct RuneTasks(Weak<Inner>);

impl TaskHost for RuneTasks {
    fn post(&self, job: Job) -> bool {
        let Some(inner) = self.0.upgrade() else {
            return false;
        };
        inner.jobs.borrow_mut().push_back(job);
        (inner.wake)();
        true
    }

    fn timer(&self, duration: Duration) -> LocalTask {
        let (done, wait) = tokio::sync::oneshot::channel::<()>();
        app_backend::runtime::handle().spawn(async move {
            tokio::time::sleep(duration).await;
            let _ = done.send(());
        });
        Box::pin(async move {
            let _ = wait.await;
        })
    }

    fn background(&self, work: Box<dyn FnOnce() + Send>) -> LocalTask {
        let (done, wait) = tokio::sync::oneshot::channel::<()>();
        app_backend::runtime::handle().spawn_blocking(move || {
            work();
            let _ = done.send(());
        });
        Box::pin(async move {
            let _ = wait.await;
        })
    }
}

/// Wakes Rune for a frame; the frame's `pump` polls the task again.
struct FrameWaker(WakeFn);

impl Wake for FrameWaker {
    fn wake(self: Arc<Self>) {
        (self.0)();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        (self.0)();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hosted() -> Hosted {
        let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
        Hosted::new(store, Mode::default(), Arc::new(|| {}))
    }

    #[test]
    fn spawned_tasks_post_jobs_that_reach_the_state_and_mark_it_changed() {
        let mut hosted = hosted();
        hosted.update(|_, cx| {
            let this = cx.handle();
            cx.spawn(Box::pin(async move {
                this.update(|_, host| {
                    host.open_url("https://teams.microsoft.com");
                    host.notify();
                })
                .await;
            }));
        });
        assert!(hosted.pump());
        assert_eq!(
            hosted.take_effects(),
            [Effect::OpenUrl("https://teams.microsoft.com".into())]
        );
        assert!(!hosted.pump(), "nothing changed since");
    }

    #[test]
    fn timers_and_background_work_finish_on_the_ui_thread() {
        let mut hosted = hosted();
        let finished = Rc::new(Cell::new(0));
        let seen = finished.clone();
        hosted.update(|_, cx| {
            let this = cx.handle();
            cx.spawn(Box::pin(async move {
                this.sleep(Duration::from_millis(5)).await;
                let doubled = this.run_blocking(|| 21 * 2).await;
                seen.set(doubled.unwrap_or_default());
            }));
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while finished.get() == 0 && std::time::Instant::now() < deadline {
            hosted.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(finished.get(), 42);
    }

    #[test]
    fn a_backend_sidebar_change_reloads_the_shared_sidebar() {
        let store = Arc::new(Store::open_in_memory().expect("in-memory store"));
        let chat = |id: &str, unread| store::ChatRecord {
            id: id.into(),
            unread,
            ..Default::default()
        };
        let mut hosted = Hosted::new(store.clone(), Mode::default(), Arc::new(|| {}));
        store
            .upsert_chats(&[
                chat("unread", true),
                chat("also-unread", true),
                chat("read", false),
            ])
            .expect("chats saved");
        hosted.apply(BackendEvent::Core(teams_core::CoreEvent::SidebarChanged));
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while hosted.state.sidebar.chats.len() < 3 && std::time::Instant::now() < deadline {
            hosted.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(hosted.state.sidebar.chats.len(), 3);
        assert_eq!(
            state::sidebar_model::unread_chat_count(&hosted.state.sidebar.chats),
            2
        );
    }

    #[derive(Default)]
    struct Attached {
        store: Option<Arc<Store>>,
        claimed: Arc<std::sync::Mutex<std::collections::HashSet<String>>>,
        read_only: bool,
    }

    impl crate::types::Actions for Attached {
        fn open(&self, _: &str) {}
        fn send(&self, _: crate::types::SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
        fn store(&self) -> Option<Arc<Store>> {
            self.store.clone()
        }
        fn claimed_outbox(
            &self,
        ) -> Option<Arc<std::sync::Mutex<std::collections::HashSet<String>>>> {
            Some(self.claimed.clone())
        }
        fn read_only(&self) -> bool {
            self.read_only
        }
        fn current_folder(&self) -> Option<std::path::PathBuf> {
            Some("account".into())
        }
    }

    #[test]
    fn attach_writes_unless_read_only_and_shares_the_outbox_rune_claims() {
        for read_only in [false, true] {
            let actions = Attached {
                store: Some(Arc::new(Store::open_in_memory().expect("in-memory store"))),
                read_only,
                ..Attached::default()
            };
            let claimed = actions.claimed.clone();
            let mut s = crate::ui::UiState::new(actions);
            attach(&mut s, Arc::new(|| {}));
            let app = s.app.as_ref().expect("a store is hosted");
            assert_eq!(app.state.mode.read_only, read_only);
            assert!(Arc::ptr_eq(&app.state.outbox_compose, &claimed));
            assert!(app.state.database.is_some(), "no personal handoff in Rune");
        }
    }

    #[test]
    fn a_handle_outliving_the_state_posts_nothing() {
        let handle = hosted().update(|_, cx| cx.handle());
        let ran = Rc::new(Cell::new(false));
        let flag = ran.clone();
        let mut task = Box::pin(async move { handle.update(move |_, _| flag.set(true)).await });
        let waker = std::task::Waker::noop();
        assert_eq!(
            task.as_mut().poll(&mut Context::from_waker(waker)),
            Poll::Ready(None)
        );
        assert!(!ran.get());
    }
}
