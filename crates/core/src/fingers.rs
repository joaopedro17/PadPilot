//! Follows every finger on the touchpad and gives each one a job.

use serde::Deserialize;

use crate::stick::Point;
use crate::touchpad::{PadSize, RawContact};

/// The edge of the touchpad that holds the buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    /// As the settings file spells it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

pub const MAX_BUTTONS: usize = 6;

/// How many ordinary buttons the bigger one counts as.
const BIGGER: f32 = 1.6;

/// One line of buttons along a whole edge of the touchpad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonLine {
    pub side: Side,
    pub buttons: usize,
    pub width_mm: f32,
    /// The button that is larger than the others.
    pub bigger: Option<usize>,
}

/// What lies under a point of the touchpad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Character,
    /// Counted from the top, or from the left on a horizontal line.
    Button(usize),
}

/// A part of the touchpad, in millimeters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl ButtonLine {
    /// The part of the touchpad where [`Self::area_at`] gives this button.
    pub fn button_rect(&self, button: usize, pad: PadSize) -> PadRect {
        let (mut left, mut right) = (0.0, pad.width_mm);
        let (mut top, mut bottom) = (0.0, pad.height_mm);
        match self.side {
            Side::Left => right = self.width_mm,
            Side::Right => left = right - self.width_mm,
            Side::Top => bottom = self.width_mm,
            Side::Bottom => top = bottom - self.width_mm,
        }
        match self.side {
            Side::Left | Side::Right => {
                top = self.start_of(button, pad.height_mm);
                bottom = self.start_of(button + 1, pad.height_mm);
            }
            Side::Top | Side::Bottom => {
                left = self.start_of(button, pad.width_mm);
                right = self.start_of(button + 1, pad.width_mm);
            }
        }
        PadRect {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn area_at(&self, at: Point, pad: PadSize) -> Area {
        let (from_edge, along, length) = match self.side {
            Side::Left => (at.x, at.y, pad.height_mm),
            Side::Right => (pad.width_mm - at.x, at.y, pad.height_mm),
            Side::Top => (at.y, at.x, pad.width_mm),
            Side::Bottom => (pad.height_mm - at.y, at.x, pad.width_mm),
        };
        if from_edge >= self.width_mm {
            return Area::Character;
        }
        let button = (1..self.buttons)
            .take_while(|&next| along >= self.start_of(next, length))
            .count();
        Area::Button(button)
    }

    /// Where a button begins on a line of this length, or the line's end for
    /// the one after the last.
    fn start_of(&self, button: usize, length: f32) -> f32 {
        let units = |before: usize| {
            let extra = self.bigger.is_some_and(|bigger| bigger < before);
            before as f32 + if extra { BIGGER - 1.0 } else { 0.0 }
        };
        length * units(button) / units(self.buttons.max(1))
    }
}

/// Decided where the finger lands and kept until it lifts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    Character,
    Button(usize),
    /// Another finger was already running the character.
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Landed,
    Down,
    /// Reported once, then the finger is forgotten.
    Lifted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finger {
    pub id: u32,
    pub job: Job,
    pub phase: Phase,
    /// Where the finger is, or was last seen when it lifted.
    pub at: Point,
}

#[derive(Debug, Default)]
pub struct Fingers {
    fingers: Vec<Finger>,
    changed: bool,
}

impl Fingers {
    /// Takes one complete frame (every contact the pad currently reports).
    /// Fingers that landed in this frame come after the ones already there.
    pub fn frame(&mut self, contacts: &[RawContact], area_at: impl Fn(Point) -> Area) -> &[Finger] {
        self.fingers.retain(|finger| finger.phase != Phase::Lifted);
        self.changed = false;
        for finger in &mut self.fingers {
            // A finger missing from the frame is treated as lifted: a missed
            // lift would leave a button pressed.
            match contacts.iter().find(|contact| contact.id == finger.id) {
                Some(contact) if contact.tip => {
                    finger.phase = Phase::Down;
                    self.changed |= finger.at != contact.position;
                    finger.at = contact.position;
                }
                _ => {
                    finger.phase = Phase::Lifted;
                    self.changed = true;
                }
            }
        }
        for contact in contacts.iter().filter(|contact| contact.tip) {
            if self.fingers.iter().any(|finger| finger.id == contact.id) {
                continue;
            }
            let job = match area_at(contact.position) {
                Area::Button(button) => Job::Button(button),
                Area::Character if self.character_is_running() => Job::Ignored,
                Area::Character => Job::Character,
            };
            self.changed = true;
            self.fingers.push(Finger {
                id: contact.id,
                job,
                phase: Phase::Landed,
                at: contact.position,
            });
        }
        &self.fingers
    }

    /// As of the last frame.
    pub fn all(&self) -> &[Finger] {
        &self.fingers
    }

    /// Whether a finger landed, moved or lifted in the last frame.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Whether a finger was on the touchpad in the last frame.
    pub fn any_down(&self) -> bool {
        self.fingers
            .iter()
            .any(|finger| finger.phase != Phase::Lifted)
    }

    fn character_is_running(&self) -> bool {
        self.fingers
            .iter()
            .any(|finger| finger.job == Job::Character && finger.phase != Phase::Lifted)
    }
}
