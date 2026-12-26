//! The settings file, `config.toml`. Missing settings take their defaults;
//! a misspelled or impossible one is an error, so it is never silently ignored.

use serde::Deserialize;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, value};

use crate::action_rpg::{
    BUTTONS, GameType, LINE_WIDTH_MM, PadSettings, Placement, Press, full_line,
};
use crate::fingers::{PadRect, Side};
use crate::free_buttons::{FreeButton, FreeButtons};
use crate::gamepad::PadButton;
use crate::profiles::MAX_PROFILES;
use crate::stick::{
    DEFAULT_DEAD_ZONE, DEFAULT_FULL_TRAVEL, LiftBehavior, SettingsError, StickSettings,
};

/// Sent by the joystick to the open settings window: come to the front.
pub const SHOW_SETTINGS: u8 = b's';

/// Written for new users. Must hold exactly the defaults.
pub const TEMPLATE: &str = "\
# PadPilot settings. Changes take effect right away, except the log level.

[game]
# \"racing\"      one finger steers a round joystick
# \"action_rpg\"  one finger runs the character, others press a line of buttons
type = \"racing\"
# Which profile of the settings window this is, from 1 to 6.
profile = 1

[action_rpg]
# \"line\" puts the buttons along one edge of the touchpad. \"free\" puts each one
# where you want it; the settings window does that and writes them here as
# \"free\", in millimetres from the touchpad's top left corner.
placement = \"line\"
# The edge of the touchpad with the buttons: \"left\", \"right\", \"top\" or \"bottom\".
side = \"left\"
# How many buttons, from 3 to 10, and how wide their line is, from 10 to 30.
# An edge that is too short for them shows fewer.
buttons = 6
line_width_mm = 16
# Makes the button \"a\" larger than the others.
bigger_a = false
# How a button is pressed: \"tap\", \"double_tap\" or \"slide_and_lift\".
press = \"tap\"
# When the running finger lifts: \"return_to_center\" stops the character,
# \"hold_position\" keeps it running.
lift_behavior = \"return_to_center\"
# As in [stick], but only for action RPGs.
full_travel_mm = 10
dead_zone = 0.05
# From 0 (off) to 1: the further the finger slides, the more each millimetre
# counts, so a short slide is enough to run at full speed.
acceleration = 0
# What each button does, from the top or from the left: \"a\", \"b\", \"x\", \"y\",
# \"lb\", \"rb\", \"lt\", \"rt\", \"dpad_left\", \"dpad_right\",
# \"dpad_up\" or \"dpad_down\". Fewer buttons use the ones in the middle.
actions = [\"dpad_right\", \"lb\", \"rb\", \"x\", \"a\", \"b\", \"dpad_left\", \"y\", \"rt\", \"lt\"]

[stick]
# Sensitivity: how far your finger moves on the touchpad, in millimetres,
# to push the stick from center to 100%. Smaller is sharper.
full_travel_mm = 10
# Dead zone: the part around the center that does nothing, as a fraction
# of the way to the edge, from 0 up to (not including) 1. 0.05 is 5%.
dead_zone = 0.05
# What happens when you lift your finger:
#   \"return_to_center\"  the stick springs back to the middle
#   \"hold_position\"     the stick stays where it is, like cruise control
lift_behavior = \"return_to_center\"

[log]
# How much goes into the log: \"error\", \"warn\", \"info\", \"debug\" or \"trace\".
# \"trace\" records every touchpad event and makes big files.
level = \"info\"
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// From 1 to [`MAX_PROFILES`].
    pub profile: usize,
    pub game_type: GameType,
    pub action_rpg: PadSettings,
    pub stick: StickSettings,
    pub log_level: LogLevel,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            profile: 1,
            game_type: GameType::default(),
            action_rpg: PadSettings::default(),
            stick: StickSettings::default(),
            log_level: LogLevel::default(),
        }
    }
}

#[derive(Debug)]
pub struct ConfigError(String);

impl ConfigError {
    pub(crate) fn new(problem: impl std::fmt::Display) -> Self {
        Self(problem.to_string())
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// `text` with these settings written into it, keeping its comments and
    /// anything else in it. A file that cannot hold them is replaced by the
    /// explained template.
    pub fn write_into(&self, text: &str) -> String {
        let written = text
            .parse::<DocumentMut>()
            .map(|document| self.written(document))
            .ok()
            .filter(|written| Config::parse(written).is_ok_and(|read| read == *self));
        written.unwrap_or_else(|| {
            let template = TEMPLATE.parse().unwrap_or_default();
            self.written(template)
        })
    }

    fn written(&self, mut document: DocumentMut) -> String {
        // Rounded, so the file shows 0.05 rather than 0.0500000007.
        let rounded = |number: f32, places: i32| {
            let factor = 10f64.powi(places);
            (f64::from(number) * factor).round() / factor
        };
        for section in ["game", "action_rpg", "stick", "log"] {
            if !document.contains_table(section) {
                document.insert(section, Item::Table(Table::new()));
            }
        }
        document["game"]["type"] = value(self.game_type.name());
        document["game"]["profile"] = value(self.profile as i64);
        let pad = &self.action_rpg;
        let section = &mut document["action_rpg"];
        section["placement"] = value(pad.placement.name());
        if let Some(free) = &pad.free {
            let written = |button: &FreeButton| {
                let place = button.place;
                let mut table = InlineTable::new();
                table.insert("does", button.action.name().into());
                for (key, mm) in [
                    ("left", place.left),
                    ("top", place.top),
                    ("right", place.right),
                    ("bottom", place.bottom),
                ] {
                    table.insert(key, rounded(mm, 1).into());
                }
                table
            };
            section["free"] = value(Array::from_iter(free.all().iter().map(written)));
        } else if let Some(section) = section.as_table_like_mut() {
            section.remove("free");
        }
        section["side"] = value(pad.side.name());
        section["buttons"] = value(pad.buttons as i64);
        section["line_width_mm"] = value(rounded(pad.line_width_mm, 1));
        section["bigger_a"] = value(pad.bigger_a);
        section["press"] = value(pad.press.name());
        section["lift_behavior"] = value(lift_name(pad.stick.lift_behavior()));
        section["full_travel_mm"] = value(rounded(pad.stick.full_travel(), 1));
        section["dead_zone"] = value(rounded(pad.stick.dead_zone(), 2));
        section["acceleration"] = value(rounded(pad.stick.acceleration(), 2));
        section["actions"] = value(Array::from_iter(pad.actions.map(PadButton::name)));
        let stick = &self.stick;
        document["stick"]["full_travel_mm"] = value(rounded(stick.full_travel(), 1));
        document["stick"]["dead_zone"] = value(rounded(stick.dead_zone(), 2));
        document["stick"]["lift_behavior"] = value(lift_name(stick.lift_behavior()));
        document["log"]["level"] = value(level_name(self.log_level));
        document.to_string()
    }

    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let file: File = toml::from_str(text).map_err(|err| ConfigError(err.to_string()))?;
        let stick = StickSettings::new(
            file.stick.lift_behavior.into(),
            file.stick.full_travel_mm,
            file.stick.dead_zone,
        )
        .map_err(|err| stick_error("stick", err))?;
        if !(1..=MAX_PROFILES).contains(&file.game.profile) {
            return Err(ConfigError(format!(
                "[game] profile must be from 1 to {MAX_PROFILES}"
            )));
        }
        Ok(Self {
            profile: file.game.profile,
            game_type: file.game.kind,
            action_rpg: file.action_rpg.check()?,
            stick,
            log_level: file.log.level,
        })
    }
}

fn stick_error(section: &str, err: SettingsError) -> ConfigError {
    let problem = match err {
        SettingsError::FullTravel => "full_travel_mm must be a number above 0",
        SettingsError::DeadZone => "dead_zone must be from 0 up to (not including) 1",
        SettingsError::Acceleration => "acceleration must be from 0 to 1",
    };
    ConfigError(format!("[{section}] {problem}"))
}

/// As the file spells them.
fn lift_name(lift: LiftBehavior) -> &'static str {
    match lift {
        LiftBehavior::ReturnToCenter => "return_to_center",
        LiftBehavior::HoldPosition => "hold_position",
    }
}

fn level_name(level: LogLevel) -> &'static str {
    match level {
        LogLevel::Error => "error",
        LogLevel::Warn => "warn",
        LogLevel::Info => "info",
        LogLevel::Debug => "debug",
        LogLevel::Trace => "trace",
    }
}

/// The file as written, before its values are checked.
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct File {
    game: GameSection,
    action_rpg: ActionRpgSection,
    stick: StickSection,
    log: LogSection,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct GameSection {
    #[serde(rename = "type")]
    kind: GameType,
    profile: usize,
}

impl Default for GameSection {
    fn default() -> Self {
        Self {
            kind: GameType::default(),
            profile: 1,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct ActionRpgSection {
    placement: Placement,
    free: Option<Vec<FreeSection>>,
    side: Side,
    buttons: usize,
    line_width_mm: f32,
    #[serde(alias = "bigger_attack")]
    bigger_a: bool,
    press: Press,
    lift_behavior: Lift,
    full_travel_mm: f32,
    dead_zone: f32,
    acceleration: f32,
    actions: Vec<PadButton>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FreeSection {
    does: PadButton,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl FreeSection {
    fn button(&self) -> FreeButton {
        FreeButton {
            action: self.does,
            place: PadRect {
                left: self.left,
                top: self.top,
                right: self.right,
                bottom: self.bottom,
            },
        }
    }
}

impl Default for ActionRpgSection {
    fn default() -> Self {
        let defaults = PadSettings::default();
        Self {
            placement: defaults.placement,
            free: None,
            side: defaults.side,
            buttons: defaults.buttons,
            line_width_mm: defaults.line_width_mm,
            bigger_a: defaults.bigger_a,
            press: defaults.press,
            lift_behavior: Lift::ReturnToCenter,
            full_travel_mm: DEFAULT_FULL_TRAVEL,
            dead_zone: DEFAULT_DEAD_ZONE,
            acceleration: 0.0,
            actions: defaults.actions.to_vec(),
        }
    }
}

impl ActionRpgSection {
    fn check(self) -> Result<PadSettings, ConfigError> {
        if !BUTTONS.contains(&self.buttons) {
            let (min, max) = (BUTTONS.start(), BUTTONS.end());
            return Err(ConfigError(format!(
                "[action_rpg] buttons must be from {min} to {max}"
            )));
        }
        if !LINE_WIDTH_MM.contains(&self.line_width_mm) {
            let (min, max) = (LINE_WIDTH_MM.start(), LINE_WIDTH_MM.end());
            return Err(ConfigError(format!(
                "[action_rpg] line_width_mm must be from {min} to {max}"
            )));
        }
        let free = self.free.map(|buttons| {
            let buttons: Vec<_> = buttons.iter().map(FreeSection::button).collect();
            FreeButtons::new(&buttons)
                .map_err(|problem| ConfigError(format!("[action_rpg] free {problem}")))
        });
        let Some(actions) = full_line(&self.actions) else {
            let max = BUTTONS.end();
            return Err(ConfigError(format!(
                "[action_rpg] actions must be {max} buttons"
            )));
        };
        Ok(PadSettings {
            placement: self.placement,
            free: free.transpose()?,
            side: self.side,
            buttons: self.buttons,
            line_width_mm: self.line_width_mm,
            bigger_a: self.bigger_a,
            press: self.press,
            stick: StickSettings::new(
                self.lift_behavior.into(),
                self.full_travel_mm,
                self.dead_zone,
            )
            .and_then(|stick| stick.with_acceleration(self.acceleration))
            .map_err(|err| stick_error("action_rpg", err))?,
            actions,
        })
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct StickSection {
    full_travel_mm: f32,
    dead_zone: f32,
    lift_behavior: Lift,
}

impl Default for StickSection {
    fn default() -> Self {
        Self {
            full_travel_mm: DEFAULT_FULL_TRAVEL,
            dead_zone: DEFAULT_DEAD_ZONE,
            lift_behavior: Lift::ReturnToCenter,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Lift {
    ReturnToCenter,
    HoldPosition,
}

impl From<Lift> for LiftBehavior {
    fn from(lift: Lift) -> Self {
        match lift {
            Lift::ReturnToCenter => Self::ReturnToCenter,
            Lift::HoldPosition => Self::HoldPosition,
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct LogSection {
    level: LogLevel,
}
