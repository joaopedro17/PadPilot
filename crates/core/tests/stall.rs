use std::time::Duration;

use padpilot_core::stall::StallReports;
use padpilot_core::watchdog::{HEARTBEAT_EVERY, SILENCE_LIMIT};

const MS: Duration = Duration::from_millis(1);

#[test]
fn heartbeats_on_time_are_not_reported() {
    let mut reports = StallReports::default();
    assert!(!reports.due(Duration::ZERO));
    assert!(!reports.due(HEARTBEAT_EVERY));
    assert!(!reports.due(299 * MS));
}

#[test]
fn a_growing_silence_is_reported_a_few_times_before_the_watchdog_steps_in() {
    let mut reports = StallReports::default();
    let due: Vec<_> = (0..SILENCE_LIMIT.as_millis() as u32)
        .step_by(100)
        .filter(|&ms| reports.due(ms * MS))
        .collect();
    assert_eq!(due, [300, 600, 900]);
}

#[test]
fn a_silence_that_is_first_seen_late_is_reported_once() {
    let mut reports = StallReports::default();
    assert!(reports.due(950 * MS));
    assert!(!reports.due(5000 * MS));
}

#[test]
fn after_the_heartbeat_returns_a_new_silence_is_reported_again() {
    let mut reports = StallReports::default();
    assert!(reports.due(300 * MS));
    assert!(!reports.due(50 * MS));
    assert!(reports.due(300 * MS));
}
