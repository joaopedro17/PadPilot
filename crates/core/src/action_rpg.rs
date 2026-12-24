//! The user's choices for action RPGs.

use serde::Deserialize;

use crate::fingers::{ButtonLine, MAX_BUTTONS, Side};
use crate::gamepad::PadButton;
use crate::overlay::layout::Pad;
use crate::stick::LiftBehavior;
use crate::touchpad::PadSize;

pub const BUTTONS: std::ops::RangeInclusive<usize> = 3..=MAX_BUTTONS;
pub const LINE_WIDTH_MM: std::ops::RangeInclusive<f32> = 10.0..=30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameType {
    #[default]
    Racing,
    ActionRpg,
}

impl GameType {
    /// As the settings file spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Racing => "racing",
            Self::ActionRpg => "action_rpg",
        }
    }
}

/// How a finger presses a button of the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Press {
    #[default]
    Tap,
    DoubleTap,
    SlideAndLift,
}

impl Press {
    /// As the settings file spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Tap => "tap",
            Self::DoubleTap => "double_tap",
            Self::SlideAndLift => "slide_and_lift",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadSettings {
    pub side: Side,
    /// Within [`BUTTONS`].
    pub buttons: usize,
    /// Within [`LINE_WIDTH_MM`].
    pub line_width_mm: f32,
    pub bigger_attack: bool,
    pub press: Press,
    /// What the character does when the finger that runs it lifts.
    pub lift_behavior: LiftBehavior,
    /// For a full line. Fewer buttons show the ones in the middle, so the
    /// rest are kept for later.
    pub actions: [PadButton; MAX_BUTTONS],
}

impl Default for PadSettings {
    fn default() -> Self {
        Self {
            side: Side::Left,
            buttons: MAX_BUTTONS,
            line_width_mm: 16.0,
            bigger_attack: false,
            press: Press::Tap,
            lift_behavior: LiftBehavior::ReturnToCenter,
            actions: PadButton::DEFAULT_LINE,
        }
    }
}

impl PadSettings {
    /// The touchpad with these settings.
    pub fn pad(&self, size: PadSize) -> Pad {
        let mut labels = self.actions;
        labels.rotate_left(self.first_shown());
        let attack = labels[..self.shown()]
            .iter()
            .position(|&label| label == PadButton::A);
        Pad {
            size,
            line: ButtonLine {
                side: self.side,
                buttons: self.shown(),
                width_mm: self.line_width_mm,
                bigger: attack.filter(|_| self.bigger_attack),
            },
            labels,
        }
    }

    /// Changes what a button does, counted among the ones shown. The button
    /// that already did it takes over the old action.
    pub fn assign(&mut self, button: usize, action: PadButton) {
        if button >= self.shown() {
            return;
        }
        let button = self.first_shown() + button;
        if let Some(other) = self.actions.iter().position(|&taken| taken == action) {
            self.actions[other] = self.actions[button];
        }
        self.actions[button] = action;
    }

    fn shown(&self) -> usize {
        self.buttons.min(MAX_BUTTONS)
    }

    fn first_shown(&self) -> usize {
        (MAX_BUTTONS - self.shown()).div_ceil(2)
    }
}
