//! The window: large sliders and buttons, so a trackpad is all it takes, and
//! no text fields that would need the on-screen keyboard.

mod pages;
mod pictures;
mod preview;
mod profiles;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{self, FontId, TextStyle, Vec2};
use padpilot_core::config::{Config, SHOW_SETTINGS, TEMPLATE};
use padpilot_core::profiles::Profiles;
use padpilot_core::touchpad::PadSize;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tracing::{Level, error, info, warn};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};

use preview::Preview;

/// Changes are written once the slider has rested this long.
const SAVE_AFTER: Duration = Duration::from_millis(300);
const WINDOW_SIZE: [f32; 2] = [760.0, 660.0];
/// The column on the left; the large picture takes the rest.
const CONTROLS_WIDTH: f32 = 376.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Layout,
    Feel,
    Profiles,
    More,
}

impl Page {
    const ALL: [Self; 4] = [Self::Layout, Self::Feel, Self::Profiles, Self::More];

    fn title(self) -> &'static str {
        match self {
            Self::Layout => "Layout",
            Self::Feel => "Feel",
            Self::Profiles => "Profiles",
            Self::More => "More",
        }
    }
}

/// What the command line asks for.
#[derive(Debug)]
pub struct Options {
    from_joystick: bool,
    pad: PadSize,
    page: Page,
}

impl Options {
    pub fn from_args(args: impl Iterator<Item = String>) -> Self {
        let mut options = Self {
            from_joystick: false,
            pad: PadSize::TYPICAL,
            page: Page::default(),
        };
        for arg in args {
            match arg.split_once('=') {
                None if arg == "--from-joystick" => options.from_joystick = true,
                Some(("--pad", size)) => options.pad = parse_size(size).unwrap_or(options.pad),
                Some(("--page", name)) => {
                    let named = |page: &Page| page.title().eq_ignore_ascii_case(name);
                    options.page = Page::ALL.into_iter().find(named).unwrap_or_default();
                }
                _ => {}
            }
        }
        options
    }
}

fn parse_size(size: &str) -> Option<PadSize> {
    let (width, height) = size.split_once('x')?;
    let millimeters = |text: &str| text.parse().ok().filter(|&mm: &f32| mm >= 1.0);
    Some(PadSize {
        width_mm: millimeters(width)?,
        height_mm: millimeters(height)?,
    })
}

pub fn run(asked: Options) -> ExitCode {
    // Never returns normally: see the end.
    let logs = padpilot_logging::logs_dir();
    let Ok(log_guard) = padpilot_logging::init(&logs, "settings", Level::INFO) else {
        return ExitCode::FAILURE;
    };
    let path = padpilot_logging::config_path();
    let profiles_path = path.with_file_name("profiles.toml");
    let (mut profiles, profiles_problem) = read_profiles(&profiles_path);
    let (config, problem) = read(&path, &profiles);
    profiles.keep(&config);
    info!(target: "settings", path = %path.display(), ?config, ?problem, ?profiles_problem, ?asked, "settings window started");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PadPilot settings")
            .with_inner_size(WINDOW_SIZE)
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(icon()),
        centered: true,
        ..Default::default()
    };
    let window = SettingsWindow {
        path,
        logs,
        config,
        problem,
        profiles_path,
        profiles,
        profiles_problem,
        deleted: None,
        unsaved_since: None,
        page: asked.page,
        preview: Preview::new(asked.pad),
    };
    let result = eframe::run_native(
        "PadPilot settings",
        options,
        Box::new(|creation| {
            large_style(&creation.egui_ctx);
            center_on_cursor_screen(creation);
            if asked.from_joystick {
                listen(creation.egui_ctx.clone());
            }
            Ok(Box::new(window))
        }),
    );
    let code = match result {
        Ok(()) => {
            info!(target: "settings", "settings window closed");
            0
        }
        Err(err) => {
            error!(target: "settings", "cannot show the settings window: {err}");
            1
        }
    };
    // The graphics library can leave the process hanging after its window
    // is gone; flush the log, then end the process for sure.
    drop(log_guard);
    std::process::exit(code)
}

struct SettingsWindow {
    path: PathBuf,
    logs: PathBuf,
    config: Config,
    /// What was wrong with the file when the window opened.
    problem: Option<String>,
    profiles_path: PathBuf,
    profiles: Profiles,
    /// What was wrong with the profiles; their file is set aside, not lost.
    profiles_problem: Option<String>,
    /// The last deleted profile, to bring it back.
    deleted: Option<Config>,
    unsaved_since: Option<Instant>,
    page: Page,
    preview: Preview,
}

/// Follows the joystick on a separate thread: comes to the front when asked,
/// and closes when the joystick ends.
fn listen(ctx: egui::Context) {
    std::thread::spawn(move || {
        for byte in std::io::stdin().lock().bytes() {
            match byte {
                Ok(SHOW_SETTINGS) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    ctx.request_repaint();
                    info!(target: "settings", "brought to the front");
                }
                Ok(_) => continue,
                Err(_) => break,
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    });
}

/// Moves the window, not visible yet, to the middle of the screen the cursor
/// is on. Without a handle it stays in the middle of the main screen.
fn center_on_cursor_screen(creation: &eframe::CreationContext<'_>) {
    let Ok(RawWindowHandle::Win32(handle)) = creation.window_handle().map(|handle| handle.as_raw())
    else {
        warn!(target: "settings", "no window handle; opening on the main screen");
        return;
    };
    let window = HWND(handle.hwnd.get() as *mut _);
    // SAFETY: plain calls on a window of this process; every pointer is to
    // a local that outlives its call.
    unsafe {
        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(
            MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        );
        let mut size = RECT::default();
        let _ = GetWindowRect(window, &mut size);
        let area = monitor.rcWork;
        let x = area.left + (area.right - area.left - (size.right - size.left)) / 2;
        let y = area.top + (area.bottom - area.top - (size.bottom - size.top)) / 2;
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = SetWindowPos(window, None, x, y, 0, 0, flags);
    }
}

/// Without a usable file, a kept profile is used, so that saving never puts
/// the defaults over one.
fn read(path: &Path, profiles: &Profiles) -> (Config, Option<String>) {
    let fallback = || profiles.all().next().cloned().unwrap_or_default();
    match std::fs::read_to_string(path) {
        Ok(text) => match Config::parse(&text) {
            Ok(config) => (config, None),
            Err(err) => (
                fallback(),
                Some(format!(
                    "config.toml has a mistake and was not used:\n{err}\nChanging a setting rewrites the file."
                )),
            ),
        },
        Err(_) => (fallback(), None),
    }
}

fn read_profiles(path: &Path) -> (Profiles, Option<String>) {
    let problem = match std::fs::read_to_string(path) {
        Ok(text) => match Profiles::parse(&text) {
            Ok(profiles) => return (profiles, None),
            Err(err) => err.to_string(),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return (Profiles::default(), None);
        }
        Err(err) => err.to_string(),
    };
    (Profiles::default(), Some(problem))
}

impl eframe::App for SettingsWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            let before = self.config.clone();
            self.controls(ui);
            if self.config != before {
                self.unsaved_since = Some(Instant::now());
            }
        });
        let resting = !ui.ctx().input(|input| input.pointer.any_down());
        match self.unsaved_since {
            Some(since) if resting && since.elapsed() >= SAVE_AFTER => self.save(),
            Some(_) => ui.ctx().request_repaint_after(Duration::from_millis(50)),
            None => {}
        }
    }

    fn on_exit(&mut self) {
        if self.unsaved_since.is_some() {
            self.save();
        }
    }
}

impl SettingsWindow {
    fn controls(&mut self, ui: &mut egui::Ui) {
        if let Some(problem) = &self.problem {
            ui.colored_label(ui.visuals().warn_fg_color, problem);
        }
        if let Some(problem) = &self.profiles_problem {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!("The other profiles could not be read:\n{problem}\nTheir file will be kept as profiles-old.toml."),
            );
        }
        ui.horizontal(|ui| {
            for page in Page::ALL {
                let tab = egui::Button::selectable(self.page == page, page.title())
                    .min_size(Vec2::new(120.0, 44.0));
                if ui.add(tab).clicked() {
                    self.page = page;
                }
            }
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(CONTROLS_WIDTH, ui.available_height()),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(CONTROLS_WIDTH);
                    egui::ScrollArea::vertical()
                        .id_salt(self.page.title())
                        .show(ui, |ui| self.page(ui));
                },
            );
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let placing = self.page == Page::Layout;
                self.preview.show(ui, &mut self.config, placing)
            });
        });
    }

    fn page(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Layout => pages::layout(ui, &mut self.config, &mut self.preview),
            Page::Feel => pages::feel(ui, &mut self.config),
            Page::Profiles => profiles::page(
                ui,
                &mut self.config,
                &mut self.profiles,
                &mut self.deleted,
                &mut self.preview,
            ),
            Page::More => match pages::more(ui, &mut self.config) {
                Some(pages::Action::OpenLogs) => self.open_logs(),
                Some(pages::Action::RestoreDefaults) => {
                    info!(target: "settings", "defaults restored");
                    self.config = Config {
                        profile: self.config.profile,
                        ..Config::default()
                    };
                }
                None => {}
            },
        }
    }

    /// Writes the profiles, then the settings in use into their file as it is
    /// now, keeping its comments. That file says which profile it holds, so
    /// stopping in between never mixes two profiles.
    fn save(&mut self) {
        self.unsaved_since = None;
        if let Err(err) = self.save_profiles() {
            // The settings file may be the only place that has the last ones.
            error!(target: "settings", path = %self.profiles_path.display(), "cannot save the profiles: {err}");
            self.problem = Some(format!("The profiles cannot be saved: {err}"));
            return;
        }
        let current = std::fs::read_to_string(&self.path).unwrap_or_else(|_| TEMPLATE.to_owned());
        let text = self.config.write_into(&current.replace("\r\n", "\n"));
        match padpilot_logging::write_text_file(&self.path, &text) {
            Ok(()) => {
                self.problem = None;
                info!(target: "settings", config = ?self.config, "settings saved");
            }
            Err(err) => {
                error!(target: "settings", path = %self.path.display(), "cannot save the settings: {err}")
            }
        }
    }

    fn save_profiles(&mut self) -> std::io::Result<()> {
        if self.profiles_problem.is_some() {
            let old = self.profiles_path.with_file_name("profiles-old.toml");
            std::fs::rename(&self.profiles_path, old)?;
            self.profiles_problem = None;
        }
        self.profiles.keep(&self.config);
        padpilot_logging::write_text_file(&self.profiles_path, &self.profiles.write())
    }

    fn open_logs(&self) {
        let _ = std::fs::create_dir_all(&self.logs);
        if let Err(err) = std::process::Command::new("explorer.exe")
            .arg(&self.logs)
            .spawn()
        {
            error!(target: "settings", "cannot open the logs folder: {err}");
        }
    }
}

/// The icon's 64-pixel image, from the same file that is built into the
/// program. Without it, the window shows egui's own logo.
fn icon() -> Arc<egui::IconData> {
    const ICO: &[u8] = include_bytes!("../../../assets/padpilot.ico");
    const SIDE: usize = 64;
    let image = (0..usize::from(u16::from_le_bytes([ICO[4], ICO[5]]))).find_map(|index| {
        let entry = &ICO[6 + 16 * index..22 + 16 * index];
        let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
        (usize::from(entry[0]) == SIDE).then(|| &ICO[offset..])
    });
    let Some(image) = image else {
        return Arc::default();
    };
    // A 32-bit bitmap after its 40-byte header, bottom row first, BGRA.
    let pixels = &image[40..40 + SIDE * SIDE * 4];
    let rgba = pixels
        .chunks(SIDE * 4)
        .rev()
        .flat_map(|row| row.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]))
        .collect();
    Arc::new(egui::IconData {
        rgba,
        width: SIDE as u32,
        height: SIDE as u32,
    })
}

/// Larger text and targets than egui's defaults, for a trackpad.
fn large_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        style.visuals.selection.bg_fill = egui::Color32::from_rgb(24, 98, 184);
        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(22.0)),
            (TextStyle::Body, FontId::proportional(17.0)),
            (TextStyle::Button, FontId::proportional(17.0)),
            (TextStyle::Monospace, FontId::monospace(15.0)),
            (TextStyle::Small, FontId::proportional(13.0)),
        ]
        .into();
        style.spacing.slider_width = 300.0;
        style.spacing.slider_rail_height = 10.0;
        style.spacing.interact_size = Vec2::new(48.0, 40.0);
        style.spacing.button_padding = Vec2::new(14.0, 10.0);
        style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    });
}
