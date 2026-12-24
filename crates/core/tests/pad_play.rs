//! Playing an action RPG: what the game's controller does for each finger.

use std::time::{Duration, Instant};

use padpilot_core::action_rpg::{PadSettings, Press};
use padpilot_core::fingers::{Fingers, Side};
use padpilot_core::gamepad::{GamepadState, PadButton, action_rpg_state};
use padpilot_core::overlay::layout::Region;
use padpilot_core::overlay::model::Overlay;
use padpilot_core::overlay::paint::Light;
use padpilot_core::stick::{Deflection, LiftBehavior, Point, StickSettings};
use padpilot_core::touchpad::{PadSize, RawContact};

const SIZE: PadSize = PadSize {
    width_mm: 120.0,
    height_mm: 60.0,
};
const A: u16 = 0x1000;
const X: u16 = 0x4000;
const RB: u16 = 0x0200;

/// Six buttons of 10 mm on the left: RB, X, A, B, Life, Y.
struct Game {
    overlay: Overlay,
    fingers: Fingers,
    start: Instant,
}

impl Game {
    fn new(change: impl Fn(&mut PadSettings)) -> Self {
        let mut settings = PadSettings {
            stick: StickSettings::new(LiftBehavior::ReturnToCenter, 10.0, 0.0).unwrap(),
            ..PadSettings::default()
        };
        change(&mut settings);
        let mut overlay = Overlay::new(settings.stick);
        overlay.set_pad(Some((settings.pad(SIZE), settings.press)));
        overlay.right_click(Region::Joystick);
        Self {
            overlay,
            fingers: Fingers::default(),
            start: Instant::now(),
        }
    }

    /// The fingers on the pad, by id and position, `ms` after the start.
    fn at(&mut self, ms: u64, contacts: &[(u32, f32, f32)]) -> GamepadState {
        let contacts: Vec<RawContact> = contacts
            .iter()
            .map(|&(id, x, y)| RawContact {
                id,
                tip: true,
                palm: false,
                position: Point { x, y },
            })
            .collect();
        let line = PadSettings::default().pad(SIZE).line;
        self.fingers.frame(&contacts, |at| line.area_at(at, SIZE));
        let now = self.start + Duration::from_millis(ms);
        self.overlay
            .fingers(self.fingers.all(), SIZE, now)
            .expect("in joystick mode")
    }

    fn tick(&mut self, ms: u64) -> Option<GamepadState> {
        self.overlay.tick(self.start + Duration::from_millis(ms))
    }

    fn lights(&self) -> [Light; 6] {
        self.overlay.touches(self.fingers.all()).buttons
    }
}

#[test]
fn every_action_reaches_its_own_controller_input() {
    let bits = [
        (PadButton::A, 0x1000),
        (PadButton::B, 0x2000),
        (PadButton::X, 0x4000),
        (PadButton::Y, 0x8000),
        (PadButton::Lb, 0x0100),
        (PadButton::Rb, 0x0200),
        (PadButton::DpadUp, 0x0001),
        (PadButton::DpadDown, 0x0002),
        (PadButton::Life, 0x0004),
        (PadButton::DpadRight, 0x0008),
    ];
    for (button, bit) in bits {
        let expected = GamepadState {
            buttons: bit,
            ..GamepadState::default()
        };
        assert_eq!(action_rpg_state(Deflection::NEUTRAL, [button]), expected);
    }
    let both = action_rpg_state(Deflection::NEUTRAL, [PadButton::Lt, PadButton::Rt]);
    assert_eq!((both.left_trigger, both.right_trigger), (255, 255));
    assert_eq!(both.buttons, 0);
    let three = action_rpg_state(
        Deflection::NEUTRAL,
        [PadButton::A, PadButton::A, PadButton::X],
    );
    assert_eq!(three.buttons, A | X);
}

#[test]
fn the_stick_runs_in_every_direction_without_touching_the_triggers() {
    let state = action_rpg_state(Deflection::new(0.0, 1.0), []);
    assert_eq!((state.left_stick_x, state.left_stick_y), (0, 32767));
    assert_eq!((state.left_trigger, state.right_trigger), (0, 0));
    let state = action_rpg_state(Deflection::new(-0.6, -0.8), []);
    assert_eq!((state.left_stick_x, state.left_stick_y), (-19660, -26214));
}

#[test]
fn one_finger_runs_while_another_presses() {
    let mut game = Game::new(|_| {});
    assert_eq!(game.at(0, &[(1, 60.0, 30.0)]), GamepadState::default());
    let running = game.at(10, &[(1, 70.0, 30.0)]);
    assert_eq!((running.left_stick_x, running.buttons), (32767, 0));
    let both = game.at(20, &[(1, 70.0, 30.0), (2, 5.0, 25.0)]);
    assert_eq!((both.left_stick_x, both.buttons), (32767, A));
    assert_eq!(game.lights()[2], Light::Pressed);
    let after = game.at(500, &[(1, 70.0, 30.0)]);
    assert_eq!((after.left_stick_x, after.buttons), (32767, 0));
    assert_eq!(game.at(510, &[]), GamepadState::default());
}

#[test]
fn a_tapped_button_stays_pressed_as_long_as_the_finger_wherever_it_slides() {
    let mut game = Game::new(|_| {});
    assert_eq!(game.at(0, &[(1, 5.0, 25.0)]).buttons, A);
    assert_eq!(game.at(900, &[(1, 60.0, 5.0)]).buttons, A);
    assert_eq!(game.tick(2000), None);
    assert_eq!(game.at(2100, &[]).buttons, 0);
}

#[test]
fn a_very_short_tap_is_held_long_enough_for_the_game_to_notice() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 5.0, 25.0)]);
    assert!(!game.overlay.release_pending());
    assert_eq!(game.at(8, &[]).buttons, A);
    assert!(game.overlay.release_pending());
    assert_eq!(game.tick(59), None);
    assert_eq!(game.tick(60), Some(GamepadState::default()));
    assert!(!game.overlay.release_pending());
    assert_eq!(game.tick(61), None);
}

#[test]
fn a_double_tap_presses_on_the_second_touch_only() {
    let mut game = Game::new(|pad| pad.press = Press::DoubleTap);
    assert_eq!(game.at(0, &[(1, 5.0, 25.0)]).buttons, 0);
    assert_eq!(game.lights()[2], Light::Aimed);
    game.at(80, &[]);
    assert_eq!(game.at(500, &[(2, 5.0, 25.0)]).buttons, A);
    assert_eq!(game.at(1500, &[(2, 5.0, 25.0)]).buttons, A);
    assert_eq!(game.at(1600, &[]).buttons, 0);
    // A third touch starts over.
    assert_eq!(game.at(1700, &[(3, 5.0, 25.0)]).buttons, 0);
}

#[test]
fn two_slow_touches_or_two_buttons_are_not_a_double_tap() {
    let mut game = Game::new(|pad| pad.press = Press::DoubleTap);
    game.at(0, &[(1, 5.0, 25.0)]);
    game.at(80, &[]);
    assert_eq!(game.at(501, &[(2, 5.0, 25.0)]).buttons, 0);
    game.at(520, &[]);
    assert_eq!(game.at(600, &[(3, 5.0, 15.0)]).buttons, 0);
}

#[test]
fn slide_and_lift_presses_the_button_the_finger_leaves_from() {
    let mut game = Game::new(|pad| pad.press = Press::SlideAndLift);
    assert_eq!(game.at(0, &[(1, 5.0, 5.0)]).buttons, 0);
    assert_eq!(game.lights()[0], Light::Aimed);
    assert_eq!(game.at(300, &[(1, 5.0, 25.0)]).buttons, 0);
    assert_eq!(game.lights()[0], Light::Off);
    assert_eq!(game.lights()[2], Light::Aimed);
    assert_eq!(game.at(310, &[]).buttons, A);
    assert_eq!(game.lights()[2], Light::Pressed);
    assert_eq!(game.tick(370), Some(GamepadState::default()));
    // Leaving the line first cancels it.
    game.at(400, &[(1, 5.0, 5.0)]);
    game.at(410, &[(1, 60.0, 5.0)]);
    assert_eq!(game.lights(), [Light::Off; 6]);
    assert_eq!(game.at(420, &[]).buttons, 0);
}

#[test]
fn two_buttons_can_be_held_together() {
    let mut game = Game::new(|_| {});
    let state = game.at(0, &[(1, 5.0, 5.0), (2, 5.0, 25.0)]);
    assert_eq!(state.buttons, A | RB);
    assert_eq!(game.at(200, &[(2, 5.0, 25.0)]).buttons, A);
}

#[test]
fn the_character_stops_on_lift_or_keeps_running_until_the_next_touch() {
    let mut game = Game::new(|pad| {
        pad.stick = StickSettings::new(LiftBehavior::HoldPosition, 10.0, 0.0).unwrap();
    });
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(10, &[(1, 70.0, 30.0)]);
    assert_eq!(game.at(20, &[]).left_stick_x, 32767);
    // One finger does everything: it taps a button while running goes on.
    let state = game.at(30, &[(1, 5.0, 25.0)]);
    assert_eq!((state.left_stick_x, state.buttons), (32767, A));
    game.at(200, &[]);
    // A touch in the character area is a new center.
    assert_eq!(game.at(300, &[(1, 40.0, 30.0)]), GamepadState::default());
    assert_eq!(game.at(310, &[(1, 30.0, 30.0)]).left_stick_x, -32767);
}

#[test]
fn leaving_joystick_mode_releases_everything() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0), (2, 5.0, 25.0)]);
    game.overlay.leave_joystick_mode();
    assert_eq!(game.lights(), [Light::Off; 6]);
    assert_eq!(game.tick(500), None);
    let now = game.start + Duration::from_millis(600);
    assert_eq!(game.overlay.fingers(game.fingers.all(), SIZE, now), None);
    game.overlay.right_click(Region::Joystick);
    assert_eq!(game.at(700, &[]), GamepadState::default());
}

#[test]
fn a_racing_window_has_no_buttons_to_press() {
    let mut game = Game::new(|_| {});
    game.overlay.set_pad(None);
    let now = game.start;
    assert_eq!(game.overlay.fingers(game.fingers.all(), SIZE, now), None);
}

#[test]
fn the_side_of_the_line_does_not_change_what_a_press_sends() {
    let settings = PadSettings {
        side: Side::Top,
        press: Press::SlideAndLift,
        ..PadSettings::default()
    };
    let mut game = Game::new(|pad| *pad = settings);
    // Lands on the first button of the tested line, lifts from the third of
    // the line on top.
    game.at(0, &[(1, 5.0, 5.0)]);
    game.at(10, &[(1, 50.0, 5.0)]);
    assert_eq!(game.at(20, &[]).buttons, A);
}
