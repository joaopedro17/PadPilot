//! Buttons the user puts anywhere on the touchpad, each with its own size.

use crate::action_rpg::BUTTONS;
use crate::fingers::{MAX_BUTTONS, PadRect, Places};
use crate::gamepad::PadButton;
use crate::stick::Point;
use crate::touchpad::PadSize;

/// How wide and how high a button can be, in millimeters.
pub const SIDE_MM: std::ops::RangeInclusive<f32> = 8.0..=80.0;
/// What always stays free of buttons, in millimeters: room to run the
/// character, and for the two fingers that leave joystick mode.
const ROOM_MM: (f32, f32) = (40.0, 30.0);
/// The size of an added button.
const NEW_SIDE_MM: f32 = 14.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FreeButton {
    pub action: PadButton,
    pub place: PadRect,
}

/// As many as [`BUTTONS`] allows, none on top of another.
#[derive(Debug, Clone, Copy)]
pub struct FreeButtons {
    count: usize,
    /// Only the first `count` mean anything.
    buttons: [FreeButton; MAX_BUTTONS],
}

impl PartialEq for FreeButtons {
    fn eq(&self, other: &Self) -> bool {
        self.all() == other.all()
    }
}

impl FreeButtons {
    pub fn new(buttons: &[FreeButton]) -> Result<Self, &'static str> {
        if !BUTTONS.contains(&buttons.len()) {
            return Err("needs 3 to 10 buttons");
        }
        for (index, button) in buttons.iter().enumerate() {
            let place = button.place;
            let is_size = |mm: f32| (SIDE_MM.start() - 0.05..=SIDE_MM.end() + 0.05).contains(&mm);
            if !is_size(place.width()) || !is_size(place.height()) {
                return Err("needs buttons from 8 to 80 wide and high");
            }
            // Also turns down numbers that are not finite.
            if !(place.left >= 0.0 && place.top >= 0.0) {
                return Err("needs buttons on the touchpad");
            }
            if buttons[..index].iter().any(|b| b.place.overlaps(&place)) {
                return Err("has buttons on top of each other");
            }
        }
        let mut all = [buttons[0]; MAX_BUTTONS];
        all[..buttons.len()].copy_from_slice(buttons);
        Ok(Self {
            count: buttons.len(),
            buttons: all,
        })
    }

    /// Starts from buttons that are already on a touchpad.
    pub fn from_places(places: &Places, labels: &[PadButton; MAX_BUTTONS], size: PadSize) -> Self {
        let mut buttons = std::array::from_fn(|button| FreeButton {
            action: labels[button],
            place: rounded_down(places.rect(button).unwrap_or_default()),
        });
        for button in &mut buttons {
            button.place = sized(button.place, button.place.width(), button.place.height());
            button.place = inside(button.place, size);
        }
        Self {
            count: places.count(),
            buttons,
        }
    }

    pub fn all(&self) -> &[FreeButton] {
        &self.buttons[..self.count]
    }

    /// Where they are on this touchpad, which may be smaller than the one
    /// they were placed on.
    pub fn places(&self, size: PadSize) -> Places {
        let rects = self.buttons.map(|button| inside(button.place, size));
        Places::new(&rects[..self.count], size)
    }

    pub fn labels(&self) -> [PadButton; MAX_BUTTONS] {
        self.buttons.map(|button| button.action)
    }

    /// Changes what a button does. The button that already did it takes over
    /// the old action.
    pub fn assign(&mut self, button: usize, action: PadButton) {
        let buttons = &mut self.buttons[..self.count];
        let Some(old) = buttons.get(button).map(|button| button.action) else {
            return;
        };
        if let Some(other) = buttons.iter_mut().find(|other| other.action == action) {
            other.action = old;
        }
        buttons[button].action = action;
    }

    /// Moves a button's center as close to `to` as the touchpad's edges
    /// allow. Returns whether it fits there; if not, nothing changes.
    pub fn move_to(&mut self, button: usize, to: Point, size: PadSize) -> bool {
        let Some(place) = self.all().get(button).map(|button| button.place) else {
            return false;
        };
        let (left, top) = (to.x - place.width() / 2.0, to.y - place.height() / 2.0);
        self.put(
            button,
            PadRect {
                left,
                top,
                right: left + place.width(),
                bottom: top + place.height(),
            },
            size,
        )
    }

    /// Changes a button's size around its center. Returns whether it fits.
    pub fn resize(&mut self, button: usize, width: f32, height: f32, size: PadSize) -> bool {
        let Some(place) = self.all().get(button).map(|button| button.place) else {
            return false;
        };
        self.put(button, sized(place, width, height), size)
    }

    /// Adds a button that does something new, near an edge. Returns whether
    /// there was room for it.
    pub fn add(&mut self, size: PadSize) -> bool {
        if self.count >= *BUTTONS.end() {
            return false;
        }
        let is_new = |action: &PadButton| self.all().iter().all(|b| b.action != *action);
        let Some(action) = PadButton::ALL.into_iter().find(is_new) else {
            return false;
        };
        let steps = |length: f32| (0..=(length / 2.0) as usize).map(|step| step as f32 * 2.0);
        let mut points: Vec<Point> = steps(size.height_mm)
            .flat_map(|y| steps(size.width_mm).map(move |x| Point { x, y }))
            .collect();
        let from_edge = |at: &Point| {
            let across = at.x.min(size.width_mm - at.x);
            across.min(at.y.min(size.height_mm - at.y))
        };
        points.sort_by(|a, b| from_edge(a).total_cmp(&from_edge(b)));
        let mut more = *self;
        more.count += 1;
        let place = sized(PadRect::default(), NEW_SIDE_MM, NEW_SIDE_MM);
        more.buttons[self.count] = FreeButton { action, place };
        let fits = points
            .into_iter()
            .any(|at| more.move_to(self.count, at, size));
        if fits {
            *self = more;
        }
        fits
    }

    /// Returns whether it was removed: a few always stay.
    pub fn remove(&mut self, button: usize) -> bool {
        if self.count <= *BUTTONS.start() || button >= self.count {
            return false;
        }
        self.buttons[button..self.count].rotate_left(1);
        self.count -= 1;
        true
    }

    fn put(&mut self, button: usize, place: PadRect, size: PadSize) -> bool {
        let place = inside(place.rounded(), size);
        let mut others = self.all().iter().enumerate();
        if others.any(|(other, b)| other != button && inside(b.place, size).overlaps(&place)) {
            return false;
        }
        let mut changed = *self;
        changed.buttons[button].place = place;
        let has_room = |buttons: &Self| buttons.places(size).has_room(ROOM_MM.0, ROOM_MM.1);
        // Without room to begin with, any change may be a way back to it.
        if !has_room(&changed) && has_room(self) {
            return false;
        }
        *self = changed;
        true
    }
}

/// The same center with another size, within [`SIDE_MM`].
fn sized(place: PadRect, width: f32, height: f32) -> PadRect {
    let limit = |mm: f32| mm.clamp(*SIDE_MM.start(), *SIDE_MM.end());
    let (width, height) = (limit(width), limit(height));
    let left = (place.left + place.right - width) / 2.0;
    let top = (place.top + place.bottom - height) / 2.0;
    PadRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// To a tenth of a millimeter, always down: neighbors keep sharing their edge,
/// and the last one does not reach past the touchpad.
fn rounded_down(place: PadRect) -> PadRect {
    // The hundredth keeps 8.0 from becoming 7.9 when it is stored as 7.999999.
    let round = |mm: f32| (mm * 10.0 + 0.01).floor() / 10.0;
    PadRect {
        left: round(place.left),
        top: round(place.top),
        right: round(place.right),
        bottom: round(place.bottom),
    }
}

/// Moved as little as needed to be on the touchpad.
fn inside(place: PadRect, size: PadSize) -> PadRect {
    let shift = |low: f32, high: f32, length: f32| {
        let last = (length * 10.0).floor() / 10.0;
        // The near edge wins over the far one.
        (last - high).min(0.0).max(-low)
    };
    let x = shift(place.left, place.right, size.width_mm);
    let y = shift(place.top, place.bottom, size.height_mm);
    PadRect {
        left: place.left + x,
        top: place.top + y,
        right: place.right + x,
        bottom: place.bottom + y,
    }
    .rounded()
}
