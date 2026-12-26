//! Maps the stick and the buttons onto a virtual Xbox controller.

use serde::Deserialize;

use crate::fingers::MAX_BUTTONS;
use crate::stick::Deflection;

/// The controller inputs PadPilot drives. `Default` is everything released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GamepadState {
    pub left_stick_x: i16,
    pub left_stick_y: i16,
    pub right_trigger: u8,
    pub left_trigger: u8,
    /// One bit per button, as an Xbox controller reports them.
    pub buttons: u16,
}

/// What a button on the touchpad presses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PadButton {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    /// "life" is its name in settings files from before 1.0.0 was released.
    #[serde(alias = "life")]
    DpadLeft,
    DpadRight,
    DpadUp,
    DpadDown,
}

impl PadButton {
    pub const ALL: [Self; 12] = [
        Self::A,
        Self::B,
        Self::X,
        Self::Y,
        Self::Lb,
        Self::Rb,
        Self::Lt,
        Self::Rt,
        Self::DpadLeft,
        Self::DpadRight,
        Self::DpadUp,
        Self::DpadDown,
    ];

    /// As the settings file spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::X => "x",
            Self::Y => "y",
            Self::Lb => "lb",
            Self::Rb => "rb",
            Self::Lt => "lt",
            Self::Rt => "rt",
            Self::DpadLeft => "dpad_left",
            Self::DpadRight => "dpad_right",
            Self::DpadUp => "dpad_up",
            Self::DpadDown => "dpad_down",
        }
    }

    /// From the top, or from the left. The most used ones are in the middle.
    pub const DEFAULT_LINE: [Self; MAX_BUTTONS] = [
        Self::DpadRight,
        Self::Lb,
        Self::Rb,
        Self::X,
        Self::A,
        Self::B,
        Self::DpadLeft,
        Self::Y,
        Self::Rt,
        Self::Lt,
    ];
}

/// The controller buttons in the window's title bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuButton {
    /// Start on older Xbox controllers.
    Menu,
    /// Back on older Xbox controllers.
    View,
}

/// Only this button pressed, with the stick centered; `None`: everything released.
pub fn menu_state(pressed: Option<MenuButton>) -> GamepadState {
    GamepadState {
        buttons: match pressed {
            Some(MenuButton::Menu) => 0x0010,
            Some(MenuButton::View) => 0x0020,
            None => 0,
        },
        ..GamepadState::default()
    }
}

/// Left/right steers, up is throttle, down is brake.
///
/// The round stick is stretched onto a square, so the ring's edge is full
/// input: throttle (or brake) stays full while steering until the diagonal,
/// and steering is at full lock from the diagonal on. In every direction,
/// the stronger of the two inputs is how far the stick is pushed.
pub fn racing_state(stick: Deflection) -> GamepadState {
    let (x, y) = square(stick);
    GamepadState {
        left_stick_x: (x * f32::from(i16::MAX)).round() as i16,
        right_trigger: trigger(y),
        left_trigger: trigger(-y),
        ..GamepadState::default()
    }
}

/// The stick runs the character; the buttons are pressed as they are.
pub fn action_rpg_state(
    stick: Deflection,
    pressed: impl IntoIterator<Item = PadButton>,
) -> GamepadState {
    let axis = |push: f32| (push * f32::from(i16::MAX)).round() as i16;
    let mut state = GamepadState {
        left_stick_x: axis(stick.x()),
        left_stick_y: axis(stick.y()),
        ..GamepadState::default()
    };
    for button in pressed {
        state.buttons |= match button {
            PadButton::DpadUp => 0x0001,
            PadButton::DpadDown => 0x0002,
            PadButton::DpadLeft => 0x0004,
            PadButton::DpadRight => 0x0008,
            PadButton::Lb => 0x0100,
            PadButton::Rb => 0x0200,
            PadButton::A => 0x1000,
            PadButton::B => 0x2000,
            PadButton::X => 0x4000,
            PadButton::Y => 0x8000,
            PadButton::Lt => {
                state.left_trigger = u8::MAX;
                0
            }
            PadButton::Rt => {
                state.right_trigger = u8::MAX;
                0
            }
        };
    }
    state
}

fn square(stick: Deflection) -> (f32, f32) {
    let (x, y) = (stick.x(), stick.y());
    let stronger = x.abs().max(y.abs());
    if stronger == 0.0 {
        return (0.0, 0.0);
    }
    let stretch = x.hypot(y) / stronger;
    (
        (x * stretch).clamp(-1.0, 1.0),
        (y * stretch).clamp(-1.0, 1.0),
    )
}

fn trigger(amount: f32) -> u8 {
    (amount.max(0.0) * f32::from(u8::MAX)).round() as u8
}
