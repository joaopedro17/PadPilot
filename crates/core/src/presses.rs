//! Turns fingers on the line into presses of its buttons.

use std::time::{Duration, Instant};

use crate::action_rpg::Press;
use crate::fingers::{Area, Finger, Job, MAX_BUTTONS, Phase};
use crate::overlay::paint::Light;
use crate::stick::Point;

/// A press lasts at least this long: a game that draws 30 times a second
/// looks at the controller every 33 ms.
const SHORTEST_PRESS: Duration = Duration::from_millis(60);
/// The second touch of a double tap comes within this time of the first.
const DOUBLE_TAP: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy)]
struct Held {
    since: Instant,
    /// The finger holding it; `None` once it lifted.
    finger: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Presses {
    press: Press,
    held: [Option<Held>; MAX_BUTTONS],
    touched: [Option<Instant>; MAX_BUTTONS],
    aimed: [bool; MAX_BUTTONS],
}

impl Presses {
    pub fn new(press: Press) -> Self {
        Self {
            press,
            held: [None; MAX_BUTTONS],
            touched: [None; MAX_BUTTONS],
            aimed: [false; MAX_BUTTONS],
        }
    }

    pub fn press(&self) -> Press {
        self.press
    }

    /// Takes the fingers of one frame.
    pub fn frame(&mut self, fingers: &[Finger], now: Instant, area_at: impl Fn(Point) -> Area) {
        self.aimed = [false; MAX_BUTTONS];
        for finger in fingers {
            let Job::Button(landed_on) = finger.job else {
                continue;
            };
            if self.press == Press::SlideAndLift {
                if let Area::Button(button) = area_at(finger.at) {
                    self.slide(button, finger.phase, now);
                }
            } else {
                self.touch(landed_on, finger, now);
            }
        }
        self.expire(now);
    }

    fn slide(&mut self, button: usize, phase: Phase, now: Instant) {
        if phase == Phase::Lifted {
            self.hold(button, None, now);
        } else if let Some(aimed) = self.aimed.get_mut(button) {
            *aimed = true;
        }
    }

    fn touch(&mut self, button: usize, finger: &Finger, now: Instant) {
        match finger.phase {
            Phase::Landed => {
                if self.press == Press::Tap || self.is_second_touch(button, now) {
                    self.hold(button, Some(finger.id), now);
                }
            }
            Phase::Down => {}
            Phase::Lifted => {
                for held in self.held.iter_mut().flatten() {
                    if held.finger == Some(finger.id) {
                        held.finger = None;
                    }
                }
            }
        }
        let is_held = self.held.get(button).is_some_and(Option::is_some);
        if finger.phase != Phase::Lifted
            && !is_held
            && let Some(aimed) = self.aimed.get_mut(button)
        {
            *aimed = true;
        }
    }

    fn is_second_touch(&mut self, button: usize, now: Instant) -> bool {
        let Some(touched) = self.touched.get_mut(button) else {
            return false;
        };
        let is_second = touched.is_some_and(|first| now.duration_since(first) <= DOUBLE_TAP);
        *touched = (!is_second).then_some(now);
        is_second
    }

    fn hold(&mut self, button: usize, finger: Option<u32>, now: Instant) {
        if let Some(held) = self.held.get_mut(button) {
            *held = Some(Held { since: now, finger });
        }
    }

    /// Ends the presses whose finger is gone and whose time is up. Returns
    /// whether there were any.
    pub fn expire(&mut self, now: Instant) -> bool {
        let mut expired = false;
        for held in &mut self.held {
            let over = |held: Held| {
                held.finger.is_none() && now.duration_since(held.since) >= SHORTEST_PRESS
            };
            if held.is_some_and(over) {
                *held = None;
                expired = true;
            }
        }
        expired
    }

    /// Whether a press is waiting for [`Self::expire`].
    pub fn release_pending(&self) -> bool {
        self.held.iter().flatten().any(|held| held.finger.is_none())
    }

    pub fn lights(&self) -> [Light; MAX_BUTTONS] {
        std::array::from_fn(|button| {
            if self.held[button].is_some() {
                Light::Pressed
            } else if self.aimed[button] {
                Light::Aimed
            } else {
                Light::Off
            }
        })
    }
}
