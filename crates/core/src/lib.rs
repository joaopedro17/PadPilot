//! Platform-independent PadPilot logic. Nothing here may depend on an
//! operating system API, so everything is testable without hardware.

pub mod action_rpg;
pub mod config;
pub mod fingers;
pub mod free_buttons;
pub mod gamepad;
mod menu_buttons;
pub mod overlay;
mod presses;
pub mod profiles;
pub mod stall;
pub mod stick;
pub mod taps;
pub mod touchpad;
pub mod watchdog;
pub mod window_state;
