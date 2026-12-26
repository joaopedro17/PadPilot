//! Tells a right-click meant to leave joystick mode from one that Windows
//! made out of a tap on a button while another finger was down.

use std::time::{Duration, Instant};

use crate::fingers::{Finger, Job, Phase};
use crate::stick::Point;

/// Fingers landing within this time of each other are one tap.
const TOGETHER: Duration = Duration::from_millis(200);
/// The right-click of a tap comes within this time of the fingers lifting.
const CLICK_DELAY: Duration = Duration::from_millis(500);
/// A finger that slid this far, in millimeters, runs the character.
const SLIDE_MM: f32 = 3.0;

#[derive(Debug, Clone, Copy)]
struct Touch {
    id: u32,
    is_button: bool,
    landed_at: Point,
    landed: Instant,
    lifted: Option<Instant>,
    slid: bool,
}

/// The touches a right-click may have come from.
#[derive(Debug, Clone, Default)]
pub struct Taps {
    touches: Vec<Touch>,
}

impl Taps {
    /// Takes the fingers of one frame.
    pub fn frame(&mut self, fingers: &[Finger], now: Instant) {
        self.touches.retain(|touch| touch.may_click(now));
        for finger in fingers {
            if finger.phase == Phase::Landed {
                self.touches.push(Touch {
                    id: finger.id,
                    is_button: matches!(finger.job, Job::Button(_)),
                    landed_at: finger.at,
                    landed: now,
                    lifted: None,
                    slid: false,
                });
                continue;
            }
            let is_same = |touch: &&mut Touch| touch.id == finger.id && touch.lifted.is_none();
            if let Some(touch) = self.touches.iter_mut().find(is_same) {
                let (x, y) = (
                    finger.at.x - touch.landed_at.x,
                    finger.at.y - touch.landed_at.y,
                );
                touch.slid |= x.hypot(y) >= SLIDE_MM;
                touch.lifted = (finger.phase == Phase::Lifted).then_some(now);
            }
        }
    }

    /// Whether a right-click now comes from playing: from the line of
    /// buttons, or while a finger was already down or running the character.
    pub fn are_playing(&self, now: Instant) -> bool {
        let recent = || self.touches.iter().filter(|touch| touch.may_click(now));
        let Some(last) = recent().map(|touch| touch.landed).max() else {
            return false;
        };
        recent()
            // Gone before the last finger landed: not part of this tap.
            .filter(|touch| touch.lifted.is_none_or(|lifted| lifted > last))
            .any(|touch| {
                touch.is_button || touch.slid || last.duration_since(touch.landed) > TOGETHER
            })
    }
}

impl Touch {
    fn may_click(&self, now: Instant) -> bool {
        self.lifted
            .is_none_or(|lifted| now.duration_since(lifted) < CLICK_DELAY)
    }
}
