//! Opens the settings window when its button is clicked. It is a program of
//! its own that ends when closed: its graphics library takes more memory than
//! the rest of PadPilot together, which the game should have.

use std::io::Write;
use std::process::{Child, ChildStdin};
use std::sync::mpsc;

use padpilot_core::config::SHOW_SETTINGS;
use padpilot_core::touchpad::PadSize;
use tracing::{error, info};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

use crate::error::Error;

const EXE: &str = "padpilot-settings.exe";

/// Starting a program can take long on a busy computer, so a separate thread
/// does it and the joystick keeps running.
pub struct SettingsWindow {
    clicks: mpsc::Sender<()>,
}

impl SettingsWindow {
    /// `pad` is the touchpad the window draws.
    pub fn new(pad: PadSize) -> Self {
        let (clicks, clicked) = mpsc::channel();
        std::thread::spawn(move || {
            // Dropping it closes the window's input, which closes the window.
            let mut open: Option<Program> = None;
            for () in clicked {
                if open.as_mut().is_some_and(|program| program.show().is_ok()) {
                    info!(target: "overlay", "settings window brought to the front");
                    continue;
                }
                open = Program::start(pad)
                    .inspect_err(
                        |err| error!(target: "overlay", "cannot open the settings window: {err}"),
                    )
                    .ok();
            }
        });
        Self { clicks }
    }

    /// Opens the window, or brings it to the front when it is open.
    pub fn open(&self) {
        let _ = self.clicks.send(());
    }
}

struct Program {
    child: Child,
    pipe: ChildStdin,
}

impl Program {
    fn start(pad: PadSize) -> Result<Self, Error> {
        let size = format!("--pad={}x{}", pad.width_mm, pad.height_mm);
        let (child, pipe) = super::helper::start(EXE, &["--from-joystick", &size])?;
        info!(target: "overlay", pid = child.id(), "settings window started");
        let program = Self { child, pipe };
        program.allow_to_front();
        Ok(program)
    }

    /// Fails when the settings window was closed.
    fn show(&mut self) -> Result<(), Error> {
        self.allow_to_front();
        self.pipe
            .write_all(&[SHOW_SETTINGS])
            .map_err(|err| Error::caused("the settings window is not listening", err))
    }

    /// The click came to this program, which may hand the front to the
    /// settings window. Nothing to do if it fails: it then just opens behind.
    fn allow_to_front(&self) {
        // SAFETY: a plain call.
        let _ = unsafe { AllowSetForegroundWindow(self.child.id()) };
    }
}
