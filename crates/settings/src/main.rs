//! PadPilot settings window. Every change is written to `config.toml` at
//! once, and the joystick picks it up while it runs.
//!
//! The joystick starts it with `--from-joystick` when its Settings button is
//! clicked; it then also closes with the joystick. `--pad=123x76` is the
//! touchpad's size, for the picture, and `--page=feel` the page to open.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod window;

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(windows)]
    return window::run(window::Options::from_args(std::env::args().skip(1)));

    #[cfg(not(windows))]
    {
        eprintln!("PadPilot only runs on Windows for now.");
        ExitCode::FAILURE
    }
}
