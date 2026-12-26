//! The title bar's Menu and View: controller buttons held with the mouse,
//! outside joystick mode.

use std::time::{Duration, Instant};

use crate::gamepad::MenuButton;

/// Even a quick click lasts this long, so the game notices it.
const SHORTEST_PRESS: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy)]
struct Held {
    button: MenuButton,
    since: Instant,
    /// The mouse button came up, or the cursor left. Coming back does not
    /// count: a new press needs a new click.
    let_go: bool,
}

/// One mouse, so at most one of the buttons is pressed.
#[derive(Debug, Clone, Default)]
pub struct MenuButtons {
    held: Option<Held>,
    /// The latest click began on one of the buttons and has not ended.
    clicking: bool,
}

impl MenuButtons {
    /// The left button went down on `button`, or on something else.
    pub fn down(&mut self, button: Option<MenuButton>, now: Instant) -> bool {
        self.clicking = button.is_some();
        if let Some(button) = button {
            self.held = Some(Held {
                button,
                since: now,
                let_go: false,
            });
        }
        self.clicking
    }

    /// The left button came up. Returns whether it had gone down on one of
    /// the buttons.
    pub fn up(&mut self) -> bool {
        std::mem::take(&mut self.clicking)
    }

    /// `under_click`: the button the mouse is holding down right now.
    /// Returns whether the press ended.
    pub fn tick(&mut self, under_click: Option<MenuButton>, now: Instant) -> bool {
        let Some(held) = &mut self.held else {
            return false;
        };
        held.let_go |= under_click != Some(held.button);
        let is_over = held.let_go && now.duration_since(held.since) >= SHORTEST_PRESS;
        is_over && self.release()
    }

    /// Ends the press at once. Returns whether there was one.
    pub fn release(&mut self) -> bool {
        self.held.take().is_some()
    }

    pub fn pressed(&self) -> Option<MenuButton> {
        self.held.map(|held| held.button)
    }
}
