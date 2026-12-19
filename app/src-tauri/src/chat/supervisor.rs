//! Keeps the model server alive: a health check every few seconds, and a limited number of restarts.
//! Past the limit the state is `Down` until the user presses Restart, so nothing retries without end.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::manager::ModelManager;

pub const CHECK_EVERY: Duration = Duration::from_secs(3);
/// One slow health answer is not a crash.
pub const FAILS_BEFORE_RESTART: u32 = 2;
pub const MAX_RESTARTS: usize = 3;
pub const RESTART_WINDOW: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Ok,
    /// The server stopped and a restart is under way or about to be.
    Recovering,
    /// Restarts ran out. The user can press Restart.
    Down,
}

/// What the supervisor looks after. The model manager in the app, a fake in tests.
pub trait Target {
    fn active(&self) -> Option<String>;
    fn healthy(&self) -> bool;
    fn restart(&self, id: &str) -> bool;
}

impl Target for ModelManager {
    fn active(&self) -> Option<String> {
        self.active_id()
    }
    fn healthy(&self) -> bool {
        self.active_is_healthy()
    }
    fn restart(&self, id: &str) -> bool {
        self.switch(id).is_ok()
    }
}

/// State the commands and the supervisor thread share.
pub struct Shared {
    health: Mutex<Health>,
    reset: AtomicBool,
    starting: AtomicBool,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            health: Mutex::new(Health::Ok),
            reset: AtomicBool::new(false),
            starting: AtomicBool::new(false),
        }
    }
}

impl Shared {
    pub fn health(&self) -> Health {
        *self.health.lock().expect("health lock")
    }

    pub fn set(&self, health: Health) {
        *self.health.lock().expect("health lock") = health;
    }

    /// True while the AI model chosen last time is being started at launch.
    pub fn starting(&self) -> bool {
        self.starting.load(Ordering::Relaxed)
    }

    /// The user pressed Restart: forget past failures so the supervisor starts fresh.
    pub fn request_reset(&self) {
        self.reset.store(true, Ordering::Relaxed);
    }
}

pub struct Supervisor {
    shared: Arc<Shared>,
    fails: u32,
    restarts: VecDeque<Instant>,
}

impl Supervisor {
    pub fn new(shared: Arc<Shared>) -> Self {
        Supervisor {
            shared,
            fails: 0,
            restarts: VecDeque::new(),
        }
    }

    /// One check. Blocks while a restart runs (the state says `Recovering` meanwhile).
    pub fn tick(&mut self, target: &impl Target, now: Instant) -> Health {
        if self.shared.reset.swap(false, Ordering::Relaxed) {
            self.fails = 0;
            self.restarts.clear();
        }
        let Some(id) = target.active() else {
            self.fails = 0;
            self.shared.set(Health::Ok);
            return Health::Ok;
        };
        if target.healthy() {
            self.fails = 0;
            self.shared.set(Health::Ok);
            return Health::Ok;
        }
        if self.shared.health() == Health::Down {
            return Health::Down;
        }
        self.fails += 1;
        if self.fails < FAILS_BEFORE_RESTART {
            return self.shared.health();
        }
        while self
            .restarts
            .front()
            .is_some_and(|start| now.duration_since(*start) > RESTART_WINDOW)
        {
            self.restarts.pop_front();
        }
        if self.restarts.len() >= MAX_RESTARTS {
            self.shared.set(Health::Down);
            return Health::Down;
        }
        self.restarts.push_back(now);
        self.shared.set(Health::Recovering);
        if target.restart(&id) {
            self.fails = 0;
            self.shared.set(Health::Ok);
        }
        self.shared.health()
    }
}

/// Starts the AI model chosen last time, in the background, so chat works after a restart of the app.
pub fn start_active(manager: Arc<ModelManager>, shared: Arc<Shared>) {
    shared.starting.store(true, Ordering::Relaxed);
    std::thread::spawn(move || {
        if let Some(id) = manager.index().active {
            let _ = manager.switch(&id);
        }
        shared.starting.store(false, Ordering::Relaxed);
    });
}

/// Runs the checks for the life of the app.
pub fn spawn(manager: Arc<ModelManager>, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        let mut supervisor = Supervisor::new(shared);
        loop {
            std::thread::sleep(CHECK_EVERY);
            supervisor.tick(&*manager, Instant::now());
        }
    });
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    struct Fake {
        active: Option<String>,
        healthy: Cell<bool>,
        restart_works: bool,
        restarts: Cell<u32>,
    }

    impl Target for Fake {
        fn active(&self) -> Option<String> {
            self.active.clone()
        }
        fn healthy(&self) -> bool {
            self.healthy.get()
        }
        fn restart(&self, _id: &str) -> bool {
            self.restarts.set(self.restarts.get() + 1);
            if self.restart_works {
                self.healthy.set(true);
            }
            self.restart_works
        }
    }

    fn fake(restart_works: bool) -> Fake {
        Fake {
            active: Some("a".into()),
            healthy: Cell::new(false),
            restart_works,
            restarts: Cell::new(0),
        }
    }

    fn supervisor() -> (Supervisor, Arc<Shared>) {
        let shared = Arc::new(Shared::default());
        (Supervisor::new(Arc::clone(&shared)), shared)
    }

    #[test]
    fn one_missed_check_does_not_restart() {
        let (mut supervisor, _) = supervisor();
        let target = fake(true);
        supervisor.tick(&target, Instant::now());
        assert_eq!(target.restarts.get(), 0);
    }

    #[test]
    fn a_dead_server_is_restarted_and_health_returns() {
        let (mut supervisor, shared) = supervisor();
        let target = fake(true);
        let now = Instant::now();
        supervisor.tick(&target, now);
        assert_eq!(supervisor.tick(&target, now), Health::Ok);
        assert_eq!(target.restarts.get(), 1);
        assert_eq!(shared.health(), Health::Ok);
    }

    #[test]
    fn restarts_stop_at_the_limit_and_state_is_down() {
        let (mut supervisor, shared) = supervisor();
        let target = fake(false);
        let now = Instant::now();
        for _ in 0..20 {
            supervisor.tick(&target, now);
        }
        assert_eq!(target.restarts.get(), MAX_RESTARTS as u32);
        assert_eq!(shared.health(), Health::Down);
    }

    /// The server dies, the supervisor restarts it; repeated `times` at moment `at`.
    fn crash_and_recover(supervisor: &mut Supervisor, target: &Fake, at: Instant, times: usize) {
        for _ in 0..times {
            target.healthy.set(false);
            for _ in 0..FAILS_BEFORE_RESTART {
                supervisor.tick(target, at);
            }
        }
    }

    #[test]
    fn a_fourth_crash_inside_the_window_is_down() {
        let (mut supervisor, shared) = supervisor();
        let target = fake(true);
        let now = Instant::now();
        crash_and_recover(&mut supervisor, &target, now, MAX_RESTARTS + 1);
        assert_eq!(target.restarts.get(), MAX_RESTARTS as u32);
        assert_eq!(shared.health(), Health::Down);
    }

    #[test]
    fn crashes_spread_over_time_are_restarted_each_time() {
        let (mut supervisor, shared) = supervisor();
        let target = fake(true);
        let start = Instant::now();
        for round in 0..=MAX_RESTARTS {
            let at = start + RESTART_WINDOW * 2 * round as u32;
            crash_and_recover(&mut supervisor, &target, at, 1);
        }
        assert_eq!(target.restarts.get(), MAX_RESTARTS as u32 + 1);
        assert_eq!(shared.health(), Health::Ok);
    }

    #[test]
    fn restart_by_the_user_clears_the_limit() {
        let (mut supervisor, shared) = supervisor();
        let target = fake(true);
        let now = Instant::now();
        crash_and_recover(&mut supervisor, &target, now, MAX_RESTARTS + 1);
        assert_eq!(shared.health(), Health::Down);
        shared.request_reset();
        shared.set(Health::Ok);
        crash_and_recover(&mut supervisor, &target, now, 1);
        assert_eq!(target.restarts.get(), MAX_RESTARTS as u32 + 1);
    }

    #[test]
    fn no_model_means_nothing_to_watch() {
        let (mut supervisor, _) = supervisor();
        let mut target = fake(true);
        target.active = None;
        assert_eq!(supervisor.tick(&target, Instant::now()), Health::Ok);
        assert_eq!(target.restarts.get(), 0);
    }
}
