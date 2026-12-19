//! Starts the watchdog process and keeps it informed.

use std::io::Write;
use std::os::windows::io::AsRawHandle;
use std::process::{Child, ChildStdin};

use padpilot_core::watchdog::Message;
use tracing::info;
use windows::Win32::Foundation::HANDLE;

use crate::error::Error;

const EXE: &str = "padpilot-watchdog.exe";

pub struct Watchdog {
    child: Child,
    pipe: ChildStdin,
}

impl Watchdog {
    /// Starts `padpilot-watchdog.exe` from this program's folder.
    pub fn start() -> Result<Self, Error> {
        let (child, pipe) = super::helper::start(EXE, &[&std::process::id().to_string()])?;
        info!(target: "watchdog", pid = child.id(), "watchdog started");
        super::priority::raise(HANDLE(child.as_raw_handle()), "watchdog");
        Ok(Self { child, pipe })
    }

    /// Fails when the watchdog is gone.
    pub fn tell(&mut self, message: Message) -> Result<(), Error> {
        self.pipe
            .write_all(&[message.byte()])
            .map_err(|err| Error::caused("the watchdog is not listening", err))
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }
}
