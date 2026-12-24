//! The user's choices for action RPGs.

use serde::Deserialize;

use crate::fingers::{ButtonLine, MAX_BUTTONS, Side};
use crate::free_buttons::FreeButtons;
use crate::gamepad::PadButton;
use crate::overlay::layout::Pad;
use crate::stick::StickSettings;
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

/// How the buttons are arranged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    #[default]
    Line,
    Free,
}

impl Placement {
    /// As the settings file spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Free => "free",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadSettings {
    pub placement: Placement,
    /// Used by [`Placement::Free`]. `None` until one is moved: they are then
    /// still where the line has them.
    pub free: Option<FreeButtons>,
    pub side: Side,
    /// Within [`BUTTONS`].
    pub buttons: usize,
    /// Within [`LINE_WIDTH_MM`].
    pub line_width_mm: f32,
    pub bigger_attack: bool,
    pub press: Press,
    /// How the finger runs the character, apart from the racing stick.
    pub stick: StickSettings,
    /// For a full line. Fewer buttons show the ones in the middle, so the
    /// rest are kept for later.
    pub actions: [PadButton; MAX_BUTTONS],
}

impl Default for PadSettings {
    fn default() -> Self {
        Self {
            placement: Placement::Line,
            free: None,
            side: Side::Left,
            buttons: MAX_BUTTONS,
            line_width_mm: 16.0,
            bigger_attack: false,
            press: Press::Tap,
            stick: StickSettings::default(),
            actions: PadButton::DEFAULT_LINE,
        }
    }
}

impl PadSettings {
    /// The touchpad with these settings.
    pub fn pad(&self, size: PadSize) -> Pad {
        match self.placement {
            Placement::Line => self.line(size),
            Placement::Free => {
                let free = self.free_buttons(size);
                Pad {
                    size,
                    places: free.places(size),
                    labels: free.labels(),
                }
            }
        }
    }

    /// The buttons of [`Placement::Free`], to change them and put them back.
    pub fn free_buttons(&self, size: PadSize) -> FreeButtons {
        self.free.unwrap_or_else(|| {
            let line = self.line(size);
            FreeButtons::from_places(&line.places, &line.labels, size)
        })
    }

    fn line(&self, size: PadSize) -> Pad {
        let mut labels = self.actions;
        labels.rotate_left(self.first_shown());
        let attack = labels[..self.shown()]
            .iter()
            .position(|&label| label == PadButton::A);
        Pad {
            size,
            places: ButtonLine {
                side: self.side,
                buttons: self.shown(),
                width_mm: self.line_width_mm,
                bigger: attack.filter(|_| self.bigger_attack),
            }
            .places(size),
            labels,
        }
    }

    /// Changes what a button does, counted among the ones shown. The button
    /// that already did it takes over the old action.
    pub fn assign(&mut self, button: usize, action: PadButton, size: PadSize) {
        if self.placement == Placement::Free {
            let mut free = self.free_buttons(size);
            free.assign(button, action);
            self.free = Some(free);
            return;
        }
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
