//! How the window reacts: normal mode (move it, use its buttons) and
//! joystick mode (the touchpad drives the stick, everything else is ignored).

use std::time::Instant;

use super::layout::{Button, Pad, Region};
use super::paint::{Light, Touches};
use crate::action_rpg::Press;
use crate::fingers::{Finger, Job, Phase};
use crate::gamepad::{
    GamepadState, MenuButton, PadButton, action_rpg_state, menu_state, racing_state,
};
use crate::menu_buttons::MenuButtons;
use crate::presses::Presses;
use crate::stick::{Contact, Deflection, Stick, StickSettings};
use crate::taps::Taps;
use crate::touchpad::PadSize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Joystick,
}

/// How the window system should treat a point of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    /// Dragging here moves the window.
    Caption,
    /// Clicks here come to the window.
    Client,
    /// Clicks here go to whatever is behind the window.
    PassThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Step the window's opacity down, wrapping to full.
    Opacity,
    /// Open the settings window.
    Settings,
    Minimize,
    Close,
}

#[derive(Debug, Clone)]
pub struct Overlay {
    mode: Mode,
    stick: Stick,
    /// In action RPGs: the pad and what is pressed on it.
    pad: Option<(Pad, Presses)>,
    taps: Taps,
    /// Never pressed in joystick mode.
    menu: MenuButtons,
}

impl Overlay {
    pub fn new(settings: StickSettings) -> Self {
        Self {
            mode: Mode::Normal,
            stick: Stick::new(settings),
            pad: None,
            taps: Taps::default(),
            menu: MenuButtons::default(),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Where to draw the knob.
    pub fn knob(&self) -> Deflection {
        self.stick.output()
    }

    pub fn hit(&self, region: Region) -> HitKind {
        match (region, self.mode) {
            (Region::Outside, _) | (Region::ResizeHandle, Mode::Joystick) => HitKind::PassThrough,
            (Region::DragArea, Mode::Normal) => HitKind::Caption,
            _ => HitKind::Client,
        }
    }

    /// Right-clicking the joystick switches mode. Returns the new mode. The
    /// stick is centered on the way in and on the way out.
    ///
    /// In an action RPG, a right-click that comes from playing is ignored.
    pub fn right_click(&mut self, region: Region, now: Instant) -> Option<Mode> {
        if region != Region::Joystick || self.is_from_playing(now) {
            return None;
        }
        self.mode = match self.mode {
            Mode::Normal => Mode::Joystick,
            Mode::Joystick => Mode::Normal,
        };
        self.release();
        self.menu.release();
        Some(self.mode)
    }

    /// Whether a right-click now comes from playing an action RPG, and not
    /// from someone who wants to leave. Racing has no such right-clicks.
    pub fn is_from_playing(&self, now: Instant) -> bool {
        self.mode == Mode::Joystick && self.pad.is_some() && self.taps.are_playing(now)
    }

    /// New settings, from the next finger movement on.
    pub fn set_settings(&mut self, settings: StickSettings) {
        self.stick.set_settings(settings);
    }

    /// The pad and how its buttons are pressed, for action RPGs; `None` for
    /// racing. A change releases every button.
    pub fn set_pad(&mut self, pad: Option<(Pad, Press)>) {
        let current = self.pad.as_ref();
        if current.map(|(pad, presses)| (*pad, presses.press())) != pad {
            self.pad = pad.map(|(pad, press)| (pad, Presses::new(press)));
        }
    }

    fn release(&mut self) {
        self.stick.reset();
        self.taps = Taps::default();
        if let Some((_, presses)) = &mut self.pad {
            *presses = Presses::new(presses.press());
        }
    }

    /// Leaves joystick mode whatever the reason. Returns whether it was on.
    pub fn leave_joystick_mode(&mut self) -> bool {
        let was_on = self.mode == Mode::Joystick;
        self.mode = Mode::Normal;
        self.release();
        was_on
    }

    /// Resizing, by the handle or by scrolling, works in normal mode only.
    pub fn can_resize(&self) -> bool {
        self.mode == Mode::Normal
    }

    /// Whether pressing the left button here starts resizing.
    pub fn starts_resize(&self, region: Region) -> bool {
        self.can_resize() && region == Region::ResizeHandle
    }

    pub fn left_click(&self, region: Region) -> Option<Command> {
        match (self.mode, region) {
            (Mode::Normal, Region::Button(Button::Opacity)) => Some(Command::Opacity),
            (Mode::Normal, Region::Button(Button::Settings)) => Some(Command::Settings),
            (Mode::Normal, Region::Button(Button::Minimize)) => Some(Command::Minimize),
            (Mode::Normal, Region::Button(Button::Close)) => Some(Command::Close),
            _ => None,
        }
    }

    /// The left button went down. On Menu or View, in normal mode, returns
    /// what the controller should report.
    pub fn menu_down(&mut self, region: Region, now: Instant) -> Option<GamepadState> {
        let button = menu_button(region).filter(|_| self.mode == Mode::Normal);
        self.menu.down(button, now).then(|| self.menu_state())
    }

    /// The left button came up. Returns whether it had gone down on Menu or
    /// View: then it is not a click on whatever is under it now.
    pub fn menu_up(&mut self) -> bool {
        self.menu.up()
    }

    /// Follows the mouse while Menu or View is pressed. `held_over`: what the
    /// cursor is on while the left button is down; `None` once it is up.
    /// Returns what the controller should report when the press ended.
    pub fn menu_tick(&mut self, held_over: Option<Region>, now: Instant) -> Option<GamepadState> {
        self.menu
            .tick(held_over.and_then(menu_button), now)
            .then(|| self.menu_state())
    }

    /// Releases Menu or View at once. Returns what the controller should
    /// report if one was pressed.
    pub fn release_menu(&mut self) -> Option<GamepadState> {
        self.menu.release().then(|| self.menu_state())
    }

    pub fn menu_pressed(&self) -> Option<MenuButton> {
        self.menu.pressed()
    }

    fn menu_state(&self) -> GamepadState {
        menu_state(self.menu.pressed())
    }

    /// Feeds the touchpad to the stick. Returns what the controller should
    /// report; `None` in normal mode, where the touchpad is just a mouse.
    pub fn contact(&mut self, contact: Contact) -> Option<GamepadState> {
        if self.mode == Mode::Normal {
            return None;
        }
        self.stick.apply(contact);
        Some(racing_state(self.stick.output()))
    }

    /// Feeds one frame of fingers to an action RPG's pad. Returns what the
    /// controller should report; `None` in normal mode and for racing.
    pub fn fingers(
        &mut self,
        fingers: &[Finger],
        size: PadSize,
        now: Instant,
    ) -> Option<GamepadState> {
        if self.mode == Mode::Normal {
            return None;
        }
        let (pad, presses) = self.pad.as_mut()?;
        self.taps.frame(fingers, now);
        presses.frame(fingers, now, |at| pad.places.area_at(at, size));
        for finger in fingers.iter().filter(|f| f.job == Job::Character) {
            if finger.phase == Phase::Landed {
                // Also stops a character that was left running.
                self.stick.reset();
            }
            self.stick.apply(match finger.phase {
                Phase::Lifted => Contact::Lifted,
                Phase::Landed | Phase::Down => Contact::Touching(finger.at),
            });
        }
        self.pad_state()
    }

    /// Releases the buttons of short taps in time. Returns what the
    /// controller should report when that changed.
    pub fn tick(&mut self, now: Instant) -> Option<GamepadState> {
        let (_, presses) = self.pad.as_mut()?;
        if !presses.expire(now) {
            return None;
        }
        self.pad_state()
    }

    /// Whether [`Self::tick`] has a button to release soon.
    pub fn release_pending(&self) -> bool {
        self.pad
            .as_ref()
            .is_some_and(|(_, presses)| presses.release_pending())
    }

    /// What the pad shows for these fingers.
    pub fn touches<'a>(&self, fingers: &'a [Finger]) -> Touches<'a> {
        Touches {
            fingers,
            buttons: self
                .pad
                .as_ref()
                .map(|(_, presses)| presses.lights())
                .unwrap_or_default(),
        }
    }

    /// The latest touches, for the log.
    pub fn taps(&self) -> &Taps {
        &self.taps
    }

    /// The names of the buttons shown this way, for the log.
    pub fn buttons(&self, light: Light) -> Vec<&'static str> {
        self.buttons_with(light).map(PadButton::name).collect()
    }

    fn buttons_with(&self, light: Light) -> impl Iterator<Item = PadButton> {
        self.pad
            .iter()
            .flat_map(|(pad, presses)| pad.labels.into_iter().zip(presses.lights()))
            .filter_map(move |(label, shown)| (shown == light).then_some(label))
    }

    fn pad_state(&self) -> Option<GamepadState> {
        self.pad.as_ref()?;
        let pressed = self.buttons_with(Light::Pressed);
        Some(action_rpg_state(self.stick.output(), pressed))
    }
}

fn menu_button(region: Region) -> Option<MenuButton> {
    match region {
        Region::Button(button) => button.menu_button(),
        _ => None,
    }
}
