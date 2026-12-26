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

pub const MAX_BUTTONS: usize = 10;

/// How many ordinary buttons the bigger one counts as.
pub(crate) const BIGGER: f32 = 1.6;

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
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PadRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl PadRect {
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    /// Sharing an edge is not overlapping.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// To a tenth of a millimeter, as the settings file keeps it.
    pub fn rounded(self) -> Self {
        let round = |mm: f32| (mm * 10.0).round() / 10.0;
        Self {
            left: round(self.left),
            top: round(self.top),
            right: round(self.right),
            bottom: round(self.bottom),
        }
    }
}

/// Where the buttons are on a touchpad, whether in a line or not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    size: PadSize,
    count: usize,
    rects: [PadRect; MAX_BUTTONS],
    room: PadRect,
}

impl Places {
    /// Only the first [`MAX_BUTTONS`] count.
    pub fn new(buttons: &[PadRect], size: PadSize) -> Self {
        let count = buttons.len().min(MAX_BUTTONS);
        let mut rects = [PadRect::default(); MAX_BUTTONS];
        rects[..count].copy_from_slice(&buttons[..count]);
        // Wide in both directions first, then large.
        let better = |a: &PadRect, b: &PadRect| {
            let sides = |r: &PadRect| (r.width().min(r.height()), r.width() * r.height());
            let ((side_a, area_a), (side_b, area_b)) = (sides(a), sides(b));
            side_a.total_cmp(&side_b).then(area_a.total_cmp(&area_b))
        };
        let room = empty_rects(&rects[..count], size)
            .max_by(better)
            .unwrap_or_default();
        Self {
            size,
            count,
            rects,
            room,
        }
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn rect(&self, button: usize) -> Option<PadRect> {
        self.rects[..self.count].get(button).copied()
    }

    /// The largest part without buttons.
    pub fn room(&self) -> PadRect {
        self.room
    }

    /// Whether some part this large has no buttons.
    pub fn has_room(&self, width: f32, height: f32) -> bool {
        empty_rects(&self.rects[..self.count], self.size)
            .any(|rect| rect.width() >= width && rect.height() >= height)
    }

    /// What is under a point of a touchpad of this size. The places stretch
    /// when it is not the one they were made for.
    pub fn area_at(&self, at: Point, pad: PadSize) -> Area {
        // A point past the edge is on it.
        let on = |at: f32, from: f32, to: f32| (at * to / from).clamp(0.0, to - 0.001);
        let x = on(at.x, pad.width_mm, self.size.width_mm);
        let y = on(at.y, pad.height_mm, self.size.height_mm);
        self.rects[..self.count]
            .iter()
            .position(|r| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map_or(Area::Character, Area::Button)
    }
}

/// The parts without buttons that cannot grow in any direction, and some
/// smaller ones: each side lies on a button or on the touchpad's edge.
fn empty_rects(buttons: &[PadRect], size: PadSize) -> impl Iterator<Item = PadRect> {
    let ends = move |edge: f32, of: fn(&PadRect) -> f32| {
        std::iter::once(edge).chain(buttons.iter().map(of))
    };
    ends(0.0, |b| b.right).flat_map(move |left| {
        ends(size.width_mm, |b| b.left)
            .filter(move |&right| right > left)
            .flat_map(move |right| {
                ends(0.0, |b| b.bottom).flat_map(move |top| {
                    ends(size.height_mm, |b| b.top)
                        .filter(move |&bottom| bottom > top)
                        .map(move |bottom| PadRect {
                            left,
                            top,
                            right,
                            bottom,
                        })
                })
            })
            .filter(move |rect| !buttons.iter().any(|button| button.overlaps(rect)))
    })
}

impl ButtonLine {
    pub fn places(&self, pad: PadSize) -> Places {
        let rects: [PadRect; MAX_BUTTONS] =
            std::array::from_fn(|button| self.button_rect(button, pad));
        Places::new(&rects[..self.buttons.min(MAX_BUTTONS)], pad)
    }

    fn button_rect(&self, button: usize, pad: PadSize) -> PadRect {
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
