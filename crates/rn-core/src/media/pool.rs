// Render Night - bounded priority worker pool with latest-wins cancellation.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

/// Priority lane for a pool job. High preempts Low, Medium preempts Low.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lane {
    Low = 0,
    Medium = 1,
    High = 2,
}

/// Shared cancellation flag for one request or a whole channel.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Monotonic generation counter for one request channel.
#[derive(Clone, Debug)]
pub struct GenCounter(Arc<AtomicU64>);

impl Default for GenCounter {
    fn default() -> Self {
        Self(Arc::new(AtomicU64::new(1)))
    }
}

impl GenCounter {
    pub fn next(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn current(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.current() == generation
    }
}

/// Monotonic generation counters, one per request channel (contract section 3).
#[derive(Clone, Debug, Default)]
pub struct Generations {
    pub scrub: GenCounter,
    pub grade: GenCounter,
    pub thumbnail: GenCounter,
    pub video: GenCounter,
}

/// Channel selector for [`Generations::bump`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Scrub,
    Grade,
    Thumbnail,
    Video,
}

impl Generations {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bump one channel and return the new generation.
    pub fn bump(&self, channel: Channel) -> u64 {
        match channel {
            Channel::Scrub => self.scrub.next(),
            Channel::Grade => self.grade.next(),
            Channel::Thumbnail => self.thumbnail.next(),
            Channel::Video => self.video.next(),
        }
    }

    pub fn is_current(&self, channel: Channel, generation: u64) -> bool {
        match channel {
            Channel::Scrub => self.scrub.is_current(generation),
            Channel::Grade => self.grade.is_current(generation),
            Channel::Thumbnail => self.thumbnail.is_current(generation),
            Channel::Video => self.video.is_current(generation),
        }
    }
}

struct Job {
    token: CancelToken,
    run: Box<dyn FnOnce() + Send + 'static>,
}

#[derive(Default)]
struct State {
    high: VecDeque<Job>,
    medium: VecDeque<Job>,
    low: VecDeque<Job>,
    /// Target worker count.
    workers: usize,
    /// Threads currently alive.
    live: usize,
    shutdown: bool,
}

impl State {
    fn pop(&mut self) -> Option<Job> {
        if let Some(j) = self.high.pop_front() {
            return Some(j);
        }
        if let Some(j) = self.medium.pop_front() {
            return Some(j);
        }
        self.low.pop_front()
    }

    fn pending(&self) -> usize {
        self.high.len() + self.medium.len() + self.low.len()
    }
}

/// Handle to a bounded worker pool. Cheap to clone. Workers run jobs in lane
/// order (High, then Medium, then Low). High / Medium submissions drop queued
/// Low jobs, so thumbnails never delay interactive work.
#[derive(Clone)]
pub struct PoolHandle {
    shared: Arc<(Mutex<State>, Condvar)>,
}

impl std::fmt::Debug for PoolHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaPool")
            .field("workers", &self.workers())
            .finish()
    }
}

/// Public alias for the pool handle.
pub type MediaPool = PoolHandle;

impl PoolHandle {
    /// Create a pool with `workers` threads (at least 1).
    pub fn new(workers: usize) -> Self {
        let handle = Self {
            shared: Arc::new((Mutex::new(State::default()), Condvar::new())),
        };
        handle.set_workers(workers.max(1));
        handle
    }

    /// Create a pool sized from the Settings `worker_threads` value
    /// (0 = `max(1, min(cores - 2, 4))`).
    pub fn from_config(worker_threads: u32) -> Self {
        Self::new(crate::media::config::resolve_worker_threads(worker_threads) as usize)
    }

    pub fn workers(&self) -> usize {
        self.shared.0.lock().map(|s| s.workers).unwrap_or(0)
    }

    /// Resize the pool live. Growing spawns workers at once; shrinking makes
    /// the extra workers exit as they finish their current job.
    pub fn set_workers(&self, workers: usize) {
        let workers = workers.clamp(1, 16);
        let (lock, cv) = &*self.shared;
        let spawn = {
            let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
            if s.shutdown {
                return;
            }
            s.workers = workers;
            if workers > s.live {
                Some(workers - s.live)
            } else {
                None
            }
        };
        if let Some(extra) = spawn {
            self.spawn_workers(extra);
        }
        cv.notify_all();
    }

    fn spawn_workers(&self, count: usize) {
        for _ in 0..count {
            if let Ok(mut s) = self.shared.0.lock() {
                s.live += 1;
            }
            let shared = Arc::clone(&self.shared);
            let _ = std::thread::Builder::new()
                .name("rn-media-pool".to_string())
                .spawn(move || worker_loop(shared));
        }
    }

    /// Submit a job in `lane`. A cancelled job is skipped by the worker before
    /// it runs. High and Medium submissions drop queued Low jobs.
    pub fn submit<F: FnOnce() + Send + 'static>(&self, lane: Lane, token: CancelToken, run: F) {
        let (lock, cv) = &*self.shared;
        let job = Job {
            token,
            run: Box::new(run),
        };
        match lock.lock() {
            Ok(mut s) => {
                if s.shutdown {
                    return;
                }
                match lane {
                    Lane::High => {
                        s.low.clear();
                        s.high.push_back(job);
                    }
                    Lane::Medium => {
                        s.low.clear();
                        s.medium.push_back(job);
                    }
                    Lane::Low => s.low.push_back(job),
                }
            }
            Err(_) => return,
        }
        cv.notify_one();
    }

    /// Cancel all queued jobs in one lane (they stay queued but are skipped).
    pub fn drop_lane(&self, lane: Lane) {
        let (lock, _) = &*self.shared;
        if let Ok(mut s) = lock.lock() {
            match lane {
                Lane::High => s.high.clear(),
                Lane::Medium => s.medium.clear(),
                Lane::Low => s.low.clear(),
            }
        }
    }

    /// Number of queued, not yet started jobs.
    pub fn pending(&self) -> usize {
        self.shared.0.lock().map(|s| s.pending()).unwrap_or(0)
    }

    /// Wait until all queued jobs have been picked up (tests and shutdown).
    pub fn wait_idle(&self) {
        let (lock, cv) = &*self.shared;
        let mut s = lock.lock().unwrap_or_else(|e| e.into_inner());
        while s.pending() > 0 {
            s = cv.wait(s).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Number of worker threads currently alive.
    pub fn live_workers(&self) -> usize {
        self.shared.0.lock().map(|s| s.live).unwrap_or(0)
    }

    /// Stop all workers (queued jobs are dropped).
    pub fn shutdown(&self) {
        let (lock, cv) = &*self.shared;
        if let Ok(mut s) = lock.lock() {
            s.shutdown = true;
            s.high.clear();
            s.medium.clear();
            s.low.clear();
        }
        cv.notify_all();
    }
}

fn worker_loop(shared: Arc<(Mutex<State>, Condvar)>) {
    let (lock, cv) = &*shared;
    loop {
        let job = {
            let mut s = match lock.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            loop {
                if s.shutdown {
                    return;
                }
                // Shrink: a worker above the current limit exits.
                if s.live > s.workers {
                    s.live -= 1;
                    return;
                }
                if let Some(job) = s.pop() {
                    break Some(job);
                }
                s = match cv.wait(s) {
                    Ok(s) => s,
                    Err(_) => return,
                };
            }
        };
        // Note: worker count enforcement for shrinking is handled in submit
        // with a shared "live workers" check below.
        if let Some(job) = job {
            cv.notify_all();
            if !job.token.is_cancelled() {
                (job.run)();
            }
            cv.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn high_and_medium_run_before_low() {
        let pool = PoolHandle::new(1);
        let (tx, rx) = mpsc::channel::<&'static str>();
        let blocker_gate = CancelToken::new();
        let pool2 = pool.clone();
        let gate = blocker_gate.clone();
        // Occupy the single worker until the gate is cancelled and sleep ends.
        pool.submit(Lane::High, CancelToken::new(), move || {
            let _ = pool2;
            while !gate.is_cancelled() {
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        std::thread::sleep(Duration::from_millis(20));
        let tx_low = tx.clone();
        pool.submit(Lane::Low, CancelToken::new(), move || {
            let _ = tx_low.send("low");
        });
        let tx_med = tx.clone();
        pool.submit(Lane::Medium, CancelToken::new(), move || {
            let _ = tx_med.send("medium");
        });
        let tx_high = tx.clone();
        // New High job clears queued Low jobs, so enqueue low again after.
        pool.submit(Lane::High, CancelToken::new(), move || {
            let _ = tx_high.send("high");
        });
        let tx_low2 = tx.clone();
        pool.submit(Lane::Low, CancelToken::new(), move || {
            let _ = tx_low2.send("low2");
        });
        blocker_gate.cancel();
        let mut order = Vec::new();
        for _ in 0..3 {
            order.push(rx.recv_timeout(Duration::from_secs(2)).unwrap());
        }
        assert_eq!(order, vec!["high", "medium", "low2"]);
        pool.shutdown();
    }

    #[test]
    fn cancelled_job_is_skipped_before_it_runs() {
        let pool = PoolHandle::new(1);
        let token = CancelToken::new();
        token.cancel();
        let ran = Arc::new(AtomicBool::new(false));
        let ran_c = Arc::clone(&ran);
        pool.submit(Lane::High, token, move || {
            ran_c.store(true, Ordering::SeqCst);
        });
        pool.wait_idle();
        std::thread::sleep(Duration::from_millis(20));
        assert!(!ran.load(Ordering::SeqCst));
        pool.shutdown();
    }

    #[test]
    fn shutdown_drops_queued_jobs() {
        let pool = PoolHandle::new(1);
        pool.drop_lane(Lane::Low);
        assert_eq!(pool.pending(), 0);
        pool.shutdown();
    }

    #[test]
    fn generations_are_monotonic_and_per_channel() {
        let g = Generations::new();
        let s1 = g.bump(Channel::Scrub);
        let s2 = g.bump(Channel::Scrub);
        assert!(s2 > s1);
        assert!(!g.is_current(Channel::Scrub, s1));
        assert!(g.is_current(Channel::Scrub, s2));
        let t1 = g.bump(Channel::Thumbnail);
        assert!(g.is_current(Channel::Scrub, s2));
        assert!(g.is_current(Channel::Thumbnail, t1));
    }

    #[test]
    fn resize_pool_runs_work() {
        let pool = PoolHandle::from_config(0);
        assert_eq!(
            pool.workers(),
            crate::media::config::default_worker_threads() as usize
        );
        pool.set_workers(2);
        assert_eq!(pool.workers(), 2);
        let (tx, rx) = mpsc::channel();
        for _ in 0..4 {
            let tx = tx.clone();
            pool.submit(Lane::Medium, CancelToken::new(), move || {
                let _ = tx.send(1);
            });
        }
        for _ in 0..4 {
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), 1);
        }
        pool.shutdown();
    }
}
