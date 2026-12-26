//! Playing an action RPG: what the game's controller does for each finger.

use std::time::{Duration, Instant};

use padpilot_core::action_rpg::{PadSettings, Press};
use padpilot_core::fingers::{Fingers, MAX_BUTTONS, Side};
use padpilot_core::gamepad::{GamepadState, PadButton, action_rpg_state};
use padpilot_core::overlay::layout::Region;
use padpilot_core::overlay::model::{Mode, Overlay};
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

/// Six buttons of 10 mm on the left: RB, X, A, B, DpadLeft, Y.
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
        overlay.right_click(Region::Joystick, Instant::now());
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
        let line = PadSettings::default().pad(SIZE).places;
        self.fingers.frame(&contacts, |at| line.area_at(at, SIZE));
        let now = self.start + Duration::from_millis(ms);
        self.overlay
            .fingers(self.fingers.all(), SIZE, now)
            .expect("in joystick mode")
    }

    fn tick(&mut self, ms: u64) -> Option<GamepadState> {
        self.overlay.tick(self.start + Duration::from_millis(ms))
    }

    /// Whether a right-click `ms` after the start leaves joystick mode.
    fn right_click_leaves(&mut self, ms: u64) -> bool {
        let now = self.start + Duration::from_millis(ms);
        self.overlay.right_click(Region::Joystick, now) == Some(Mode::Normal)
    }

    fn lights(&self) -> [Light; MAX_BUTTONS] {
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
        (PadButton::DpadLeft, 0x0004),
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
    assert_eq!(game.lights(), [Light::Off; MAX_BUTTONS]);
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
    assert_eq!(game.lights(), [Light::Off; MAX_BUTTONS]);
    assert_eq!(game.tick(500), None);
    let now = game.start + Duration::from_millis(600);
    assert_eq!(game.overlay.fingers(game.fingers.all(), SIZE, now), None);
    game.overlay.right_click(Region::Joystick, Instant::now());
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

#[test]
fn a_tap_beside_a_finger_that_is_already_down_never_leaves_joystick_mode() {
    // On the line, and just beside it.
    for x in [5.0, 14.0, 40.0] {
        let mut game = Game::new(|_| {});
        // The first finger only rests.
        game.at(0, &[(1, 60.0, 30.0)]);
        game.at(201, &[(1, 60.0, 30.0), (2, x, 25.0)]);
        assert!(!game.right_click_leaves(210), "{x}");
        game.at(260, &[(1, 60.0, 30.0)]);
        assert!(!game.right_click_leaves(270), "{x}");
        assert_eq!(game.overlay.mode(), Mode::Joystick);
    }
}

#[test]
fn the_right_click_of_a_tap_may_come_after_the_running_finger_lifted() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(1000, &[(1, 60.0, 30.0), (2, 40.0, 25.0)]);
    game.at(1060, &[(1, 60.0, 30.0)]);
    game.at(1080, &[]);
    // Up to half a second after the tapping finger lifted.
    assert!(!game.right_click_leaves(1559));
    assert!(game.right_click_leaves(1560));
}

#[test]
fn an_ignored_right_click_changes_nothing_in_the_game() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    let before = game.at(300, &[(1, 70.0, 30.0), (2, 5.0, 25.0)]);
    assert!(!game.right_click_leaves(310));
    assert_eq!(game.at(320, &[(1, 70.0, 30.0), (2, 5.0, 25.0)]), before);
    assert_eq!((before.left_stick_x, before.buttons), (32767, A));
}

#[test]
fn a_running_finger_alone_blocks_the_right_click_until_it_lifts() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(50, &[(1, 60.0, 27.0)]);
    // Back where it landed, it is still the finger that runs.
    game.at(90, &[(1, 60.0, 30.0)]);
    assert!(!game.right_click_leaves(100));
    game.at(5000, &[]);
    assert!(game.right_click_leaves(5500));
}

#[test]
fn taps_on_the_line_never_leave_joystick_mode() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 5.0, 5.0), (2, 5.0, 25.0)]);
    game.at(60, &[]);
    assert!(!game.right_click_leaves(70));
    // One of the two on the line is enough.
    game.at(1000, &[(1, 40.0, 5.0), (2, 5.0, 25.0)]);
    game.at(1060, &[]);
    assert!(!game.right_click_leaves(1070));
}

#[test]
fn two_fingers_that_land_together_leave_joystick_mode() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(200, &[(1, 60.0, 30.0), (2, 80.0, 30.0)]);
    game.at(250, &[]);
    assert!(game.right_click_leaves(260));
}

#[test]
fn resting_fingers_may_press_the_touchpad_slowly_to_leave() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0), (2, 80.0, 30.0)]);
    game.at(3000, &[(1, 62.0, 31.0), (2, 81.0, 30.0)]);
    assert!(game.right_click_leaves(3010));
}

#[test]
fn lifting_and_tapping_with_two_fingers_leaves_at_once() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(500, &[(1, 70.0, 30.0), (2, 5.0, 25.0)]);
    game.at(600, &[]);
    // The touchpad gives new fingers the numbers of the old ones.
    game.at(650, &[(1, 60.0, 30.0), (2, 80.0, 30.0)]);
    game.at(700, &[]);
    assert!(game.right_click_leaves(710));
    assert_eq!(game.overlay.mode(), Mode::Normal);
}

#[test]
fn with_no_finger_on_the_touchpad_a_right_click_leaves() {
    let mut game = Game::new(|_| {});
    assert!(game.right_click_leaves(0));
}

#[test]
fn fingers_from_the_last_time_do_not_block_the_right_click() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(50, &[(1, 70.0, 30.0)]);
    game.overlay.leave_joystick_mode();
    game.overlay.right_click(Region::Joystick, game.start);
    assert!(game.right_click_leaves(60));
}

#[test]
fn racing_always_leaves_whatever_the_fingers_did() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(50, &[(1, 70.0, 30.0)]);
    game.overlay.set_pad(None);
    assert!(game.right_click_leaves(60));
}

#[test]
fn a_touchpad_that_went_silent_lets_go_of_everything() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(300, &[(1, 70.0, 30.0), (2, 5.0, 25.0)]);
    assert!(game.fingers.any_down());
    assert_eq!(game.at(800, &[]), GamepadState::default());
    assert!(!game.fingers.any_down());
    assert!(game.right_click_leaves(1300));
}

#[test]
fn a_finger_that_ran_sideways_blocks_the_right_click() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(50, &[(1, 57.0, 30.0)]);
    assert!(!game.right_click_leaves(60));
}

#[test]
fn a_finger_that_lifts_as_the_tap_lands_is_not_part_of_it() {
    let mut game = Game::new(|_| {});
    game.at(0, &[(1, 60.0, 30.0)]);
    game.at(300, &[(1, 70.0, 30.0)]);
    game.at(310, &[(2, 60.0, 30.0), (3, 80.0, 30.0)]);
    assert!(game.right_click_leaves(360));
}

#[test]
fn a_resting_finger_changes_nothing_to_draw() {
    let mut game = Game::new(|_| {});
    let mut changes = |ms, contacts: &[(u32, f32, f32)]| {
        game.at(ms, contacts);
        game.fingers.changed()
    };
    assert!(!changes(0, &[]));
    assert!(changes(10, &[(1, 60.0, 30.0)]));
    assert!(!changes(20, &[(1, 60.0, 30.0)]));
    assert!(changes(30, &[(1, 60.0, 30.1)]));
    // Another finger lands, then rests while the first one moves.
    assert!(changes(40, &[(1, 60.0, 30.1), (2, 5.0, 25.0)]));
    assert!(changes(50, &[(1, 61.0, 30.1), (2, 5.0, 25.0)]));
    assert!(!changes(60, &[(1, 61.0, 30.1), (2, 5.0, 25.0)]));
    assert!(changes(70, &[(2, 5.0, 25.0)]));
    assert!(!changes(80, &[(2, 5.0, 25.0)]));
    assert!(changes(90, &[]));
    assert!(!changes(100, &[]));
}

#[test]
fn the_log_names_the_buttons() {
    let mut game = Game::new(|pad| pad.press = Press::DoubleTap);
    game.at(0, &[(1, 5.0, 25.0)]);
    assert_eq!(game.overlay.buttons(Light::Aimed), ["a"]);
    game.at(80, &[]);
    game.at(200, &[(1, 5.0, 25.0), (2, 5.0, 5.0)]);
    assert_eq!(game.overlay.buttons(Light::Pressed), ["a"]);
    assert_eq!(game.overlay.buttons(Light::Aimed), ["rb"]);
}
