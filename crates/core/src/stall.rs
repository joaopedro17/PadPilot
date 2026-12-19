//! When a missing heartbeat is worth a line in the log. The watchdog ends a
//! stuck main app, so what it was doing must be logged before that.

use std::time::Duration;

use crate::watchdog::SILENCE_LIMIT;

/// One report each time the silence grows by this much, up to [`SILENCE_LIMIT`].
const REPORT_EVERY: Duration = Duration::from_millis(300);

#[derive(Debug, Default)]
pub struct StallReports {
    reported: u128,
}

impl StallReports {
    /// Whether to report now, `silence` after the last heartbeat.
    pub fn due(&mut self, silence: Duration) -> bool {
        let reached = silence.min(SILENCE_LIMIT).as_millis() / REPORT_EVERY.as_millis();
        let due = reached > self.reported;
        self.reported = reached;
        due
    }
}
