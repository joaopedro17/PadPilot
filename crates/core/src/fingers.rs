//! Follows every finger on the touchpad and gives each one a job.

use crate::stick::Point;
use crate::touchpad::{PadSize, RawContact};

/// The edge of the touchpad that holds the buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

pub const MAX_BUTTONS: usize = 6;

/// One line of equal buttons along a whole edge of the touchpad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ButtonLine {
    pub side: Side,
    pub buttons: usize,
    pub width_mm: f32,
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
        let share = |length: f32, end: usize| length * end as f32 / self.buttons.max(1) as f32;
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
                top = share(pad.height_mm, button);
                bottom = share(pad.height_mm, button + 1);
            }
            Side::Top | Side::Bottom => {
                left = share(pad.width_mm, button);
                right = share(pad.width_mm, button + 1);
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
        // The cast turns anything before the first button into 0.
        let button = (along / length * self.buttons as f32) as usize;
        Area::Button(button.min(self.buttons.saturating_sub(1)))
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
}

impl Fingers {
    /// Takes one complete frame (every contact the pad currently reports).
    /// Fingers that landed in this frame come after the ones already there.
    pub fn frame(&mut self, contacts: &[RawContact], area_at: impl Fn(Point) -> Area) -> &[Finger] {
        self.fingers.retain(|finger| finger.phase != Phase::Lifted);
        for finger in &mut self.fingers {
            // A finger missing from the frame is treated as lifted: a missed
            // lift would leave a button pressed.
            match contacts.iter().find(|contact| contact.id == finger.id) {
                Some(contact) if contact.tip => {
                    finger.phase = Phase::Down;
                    finger.at = contact.position;
                }
                _ => finger.phase = Phase::Lifted,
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

    fn character_is_running(&self) -> bool {
        self.fingers
            .iter()
            .any(|finger| finger.job == Job::Character && finger.phase != Phase::Lifted)
    }
}
