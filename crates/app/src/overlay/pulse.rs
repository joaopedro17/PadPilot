//! Logs what the window's thread is doing when its heartbeat is late. A
//! separate thread watches, so the log has it even if the window's thread
//! never comes back.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use padpilot_core::stall::StallReports;
use tracing::warn;
use windows::Win32::UI::WindowsAndMessaging::WM_NCLBUTTONDOWN;

const CHECK_EVERY: Duration = Duration::from_millis(100);
/// Handling one window message longer than this is logged.
const SLOW_MESSAGE: Duration = Duration::from_millis(100);
/// No message is being handled: the thread waits for one.
const WAITING: u32 = 0;

/// Written by the window's thread, read by the watching one. The values are
/// only for the log, so they need not agree with each other exactly.
struct Shared {
    started: Instant,
    /// Milliseconds since `started`.
    last_beat: AtomicU64,
    handled_since_beat: AtomicU64,
    /// The window message being handled, or [`WAITING`].
    message: AtomicU32,
}

#[derive(Clone)]
pub struct Pulse(Arc<Shared>);

impl Pulse {
    /// Starts watching. Call it when heartbeats start.
    pub fn start() -> Self {
        let pulse = Self(Arc::new(Shared {
            started: Instant::now(),
            last_beat: AtomicU64::new(0),
            handled_since_beat: AtomicU64::new(0),
            message: AtomicU32::new(WAITING),
        }));
        let shared = Arc::downgrade(&pulse.0);
        std::thread::spawn(move || {
            let mut reports = StallReports::default();
            loop {
                let slept = Instant::now();
                std::thread::sleep(CHECK_EVERY);
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                shared.check(&mut reports, slept.elapsed());
            }
        });
        pulse
    }

    pub fn beat(&self) {
        let now = self.0.started.elapsed().as_millis() as u64;
        self.0.last_beat.store(now, Ordering::Relaxed);
        self.0.handled_since_beat.store(0, Ordering::Relaxed);
    }

    /// Runs the handling of one window message.
    pub fn handling(&self, message: u32, handle: impl FnOnce()) {
        let started = Instant::now();
        self.0.message.store(message, Ordering::Relaxed);
        handle();
        self.0.message.store(WAITING, Ordering::Relaxed);
        self.0.handled_since_beat.fetch_add(1, Ordering::Relaxed);
        let took = started.elapsed();
        // Dragging the window lasts as long as the user holds it; heartbeats go on.
        if took >= SLOW_MESSAGE && message != WM_NCLBUTTONDOWN {
            warn!(target: "overlay", message = format!("{message:#06x}"), ?took, "slow window message");
        }
    }
}

impl Shared {
    /// `slept`: how long this thread's short sleep really took. Much longer
    /// than [`CHECK_EVERY`] means the whole computer is too busy.
    fn check(&self, reports: &mut StallReports, slept: Duration) {
        let last_beat = Duration::from_millis(self.last_beat.load(Ordering::Relaxed));
        let silence = self.started.elapsed().saturating_sub(last_beat);
        if !reports.due(silence) {
            return;
        }
        let doing = match self.message.load(Ordering::Relaxed) {
            WAITING => "waiting for a message".to_owned(),
            message => format!("handling message {message:#06x}"),
        };
        let handled = self.handled_since_beat.load(Ordering::Relaxed);
        warn!(target: "overlay", ?silence, doing, handled, ?slept, "heartbeat is late");
    }
}
