//! Lets the joystick and the watchdog run while the game keeps the processor
//! busy. Both need it only for moments at a time, so the game does not slow
//! down; without it, steering and heartbeats have waited for most of a second.

use std::ffi::c_void;
use std::mem::size_of;

use tracing::{info, warn};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::{
    HIGH_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetPriorityClass, SetProcessInformation,
};

/// `process` needs the right to change it, which this program has for itself
/// and for the programs it starts. On failure it just runs as before.
pub fn raise(process: HANDLE, name: &str) {
    // Controlled but not on: never saved power for by running it slowly.
    let full_speed = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    // SAFETY: `full_speed` outlives the call and its size is given.
    let raised = unsafe {
        SetPriorityClass(process, HIGH_PRIORITY_CLASS).and(SetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&raw const full_speed).cast::<c_void>(),
            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        ))
    };
    match raised {
        Ok(()) => info!(target: "app", name, "priority raised"),
        Err(err) => warn!(target: "app", name, "cannot raise the priority: {err}"),
    }
}
