//! Where PadPilot keeps its files, and the log setup shared by its programs.
//!
//! Lines look like `2026-11-15 12:00:00.123  INFO controller: connected`.
//! The component name is the event's `target`.

use std::io;
use std::path::{Path, PathBuf};

use tracing::Level;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::fmt::time::ChronoLocal;

/// Daily log files older than this many days are deleted.
const KEPT_LOG_FILES: usize = 14;

/// Keeps the background writer alive. Dropping it flushes the log.
pub type LogGuard = WorkerGuard;

/// `%LOCALAPPDATA%\PadPilot\logs`, or the temp folder when that is unavailable.
pub fn logs_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("PadPilot")
        .join("logs")
}

/// `%APPDATA%\PadPilot`: the user's settings and the saved window state.
/// A build being tested has its own folder next to it.
pub fn settings_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    roaming_dir().join(settings_folder(&exe))
}

/// The settings of the released PadPilot on this computer, for a build being
/// tested to start from. `None` when this is not such a build.
pub fn released_config_path() -> Option<PathBuf> {
    let released = roaming_dir().join(RELEASED);
    (settings_dir() != released).then(|| released.join("config.toml"))
}

fn roaming_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

const RELEASED: &str = "PadPilot";

/// A released PadPilot rejects settings it does not know, so a program still
/// in cargo's `target` folder must not write into the released one's file.
pub fn settings_folder(exe: &Path) -> &'static str {
    if exe.components().any(|part| part.as_os_str() == "target") {
        "PadPilot test"
    } else {
        RELEASED
    }
}

/// The user's settings file.
pub fn config_path() -> PathBuf {
    settings_dir().join("config.toml")
}

/// Writes a text file the user may open in Notepad (Windows line endings),
/// through a temporary file, so a crash mid-write never leaves half a file.
pub fn write_text_file(path: &Path, text: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("new");
    std::fs::write(&temporary, text.replace("\r\n", "\n").replace('\n', "\r\n"))?;
    std::fs::rename(&temporary, path)
}

/// Starts logging to `<dir>/<component>.<date>.log` through a background
/// writer, and makes panics leave a trace in it.
pub fn init(dir: &Path, component: &str, level: Level) -> io::Result<LogGuard> {
    std::fs::create_dir_all(dir)?;
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(component)
        .filename_suffix("log")
        .max_log_files(KEPT_LOG_FILES)
        .build(dir)
        .map_err(io::Error::other)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_timer(ChronoLocal::new("%Y-%m-%d %H:%M:%S%.3f".to_owned()))
        .with_max_level(level)
        .try_init()
        .map_err(io::Error::other)?;
    log_panics(component.to_owned());
    Ok(guard)
}

fn log_panics(component: String) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(target: "panic", component, "{info}");
        default_hook(info);
    }));
}
