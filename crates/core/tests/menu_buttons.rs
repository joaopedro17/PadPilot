//! Menu and View in the title bar: controller buttons held with the mouse.

use std::time::{Duration, Instant};

use padpilot_core::action_rpg::PadSettings;
use padpilot_core::gamepad::{GamepadState, MenuButton, menu_state};
use padpilot_core::overlay::layout::{Button, Layout, Region};
use padpilot_core::overlay::model::{HitKind, Mode, Overlay};
use padpilot_core::stick::StickSettings;
use padpilot_core::touchpad::PadSize;
use padpilot_core::watchdog::{Action, Heard, Message, Watch};

const MENU: Region = Region::Button(Button::Menu);
const VIEW: Region = Region::Button(Button::View);
const START: u16 = 0x0010;
const BACK: u16 = 0x0020;
const RELEASED: GamepadState = GamepadState {
    left_stick_x: 0,
    left_stick_y: 0,
    right_trigger: 0,
    left_trigger: 0,
    buttons: 0,
};

/// Only this button: the stick centered and nothing else pressed.
fn only(buttons: u16) -> GamepadState {
    GamepadState {
        buttons,
        ..RELEASED
    }
}

/// The window, and a clock in milliseconds.
struct Window {
    model: Overlay,
    start: Instant,
}

impl Window {
    fn racing() -> Self {
        Self {
            model: Overlay::new(StickSettings::default()),
            start: Instant::now(),
        }
    }

    fn action_rpg() -> Self {
        let mut window = Self::racing();
        let settings = PadSettings::default();
        window
            .model
            .set_pad(Some((settings.pad(PadSize::TYPICAL), settings.press)));
        window
    }

    fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    fn down(&mut self, ms: u64, on: Region) -> Option<GamepadState> {
        self.model.menu_down(on, self.at(ms))
    }

    /// The mouse button is still held, with the cursor here.
    fn held(&mut self, ms: u64, over: Region) -> Option<GamepadState> {
        self.model.menu_tick(Some(over), self.at(ms))
    }

    /// The mouse button is up.
    fn up(&mut self, ms: u64) -> Option<GamepadState> {
        self.model.menu_tick(None, self.at(ms))
    }
}

#[test]
fn menu_is_xbox_start_and_view_is_xbox_back() {
    assert_eq!(menu_state(Some(MenuButton::Menu)), only(START));
    assert_eq!(menu_state(Some(MenuButton::View)), only(BACK));
    assert_eq!(menu_state(None), RELEASED);
}

#[test]
fn mouse_down_presses_only_that_button_in_every_game_type() {
    for new in [Window::racing, Window::action_rpg] {
        assert_eq!(new().down(0, MENU), Some(only(START)));
        assert_eq!(new().down(0, VIEW), Some(only(BACK)));
    }
}

#[test]
fn holding_the_click_holds_the_button_until_mouse_up() {
    let mut window = Window::racing();
    window.down(0, VIEW);
    for ms in [10, 100, 1_000, 60_000] {
        assert_eq!(window.held(ms, VIEW), None);
        assert_eq!(window.model.menu_pressed(), Some(MenuButton::View));
    }
    assert_eq!(window.up(60_010), Some(RELEASED));
    assert_eq!(window.model.menu_pressed(), None);
    assert_eq!(window.up(60_020), None, "released once");
}

#[test]
fn a_quick_click_lasts_100_ms() {
    let mut window = Window::racing();
    window.down(0, MENU);
    assert_eq!(window.up(1), None);
    assert_eq!(window.up(99), None);
    assert_eq!(window.model.menu_pressed(), Some(MenuButton::Menu));
    assert_eq!(window.up(100), Some(RELEASED));
}

#[test]
fn leaving_the_button_releases_it_and_coming_back_does_not_press_it() {
    for elsewhere in [MENU, Region::DragArea, Region::Joystick, Region::Outside] {
        let mut window = Window::racing();
        window.down(0, VIEW);
        assert_eq!(window.held(500, elsewhere), Some(RELEASED), "{elsewhere:?}");
        assert_eq!(window.held(510, VIEW), None);
        assert_eq!(window.model.menu_pressed(), None);
    }
}

#[test]
fn leaving_during_a_quick_click_still_lets_it_last_100_ms() {
    let mut window = Window::racing();
    window.down(0, MENU);
    assert_eq!(window.held(20, Region::DragArea), None);
    assert_eq!(window.held(50, MENU), None);
    assert_eq!(window.held(100, MENU), Some(RELEASED));
}

#[test]
fn a_forced_release_is_immediate_and_final() {
    // The window is minimized or closed, or the mouse is taken away.
    let mut window = Window::racing();
    window.down(0, VIEW);
    assert_eq!(window.model.release_menu(), Some(RELEASED));
    assert_eq!(window.held(10, VIEW), None);
    assert_eq!(window.model.menu_pressed(), None);
    assert_eq!(window.model.release_menu(), None);
}

#[test]
fn starting_joystick_mode_releases_the_button() {
    for new in [Window::racing, Window::action_rpg] {
        let mut window = new();
        window.down(0, VIEW);
        let now = window.at(10);
        assert_eq!(
            window.model.right_click(Region::Joystick, now),
            Some(Mode::Joystick)
        );
        assert_eq!(window.model.menu_pressed(), None);
        assert_eq!(window.held(20, VIEW), None);
    }
}

#[test]
fn joystick_mode_does_not_press_them() {
    let mut window = Window::racing();
    let now = window.at(0);
    window.model.right_click(Region::Joystick, now);
    assert_eq!(window.down(10, MENU), None);
    assert_eq!(window.model.menu_pressed(), None);
}

#[test]
fn ending_joystick_mode_that_was_off_keeps_the_press_known() {
    // Forgetting it here would leave the controller holding the button.
    let mut window = Window::racing();
    window.down(0, VIEW);
    assert!(!window.model.leave_joystick_mode());
    assert_eq!(window.model.release_menu(), Some(RELEASED));
}

#[test]
fn only_one_of_them_is_pressed_at_a_time() {
    let mut window = Window::racing();
    window.down(0, MENU);
    window.up(10);
    assert_eq!(window.down(50, VIEW), Some(only(BACK)));
    assert_eq!(window.held(120, VIEW), None);
    assert_eq!(window.up(160), Some(RELEASED));
}

#[test]
fn a_press_that_ends_on_another_button_does_not_click_it() {
    let mut window = Window::racing();
    window.down(0, VIEW);
    window.held(200, Region::Button(Button::Close));
    assert!(window.model.menu_up());
    assert!(!window.model.menu_up(), "only the click that began there");

    window.down(300, MENU);
    window.model.release_menu();
    assert!(window.model.menu_up());

    window.down(400, MENU);
    window.down(500, Region::Button(Button::Close));
    assert!(!window.model.menu_up());
}

#[test]
fn nothing_else_presses_or_is_changed_by_them() {
    let mut window = Window::racing();
    for region in [
        Region::DragArea,
        Region::Button(Button::Opacity),
        Region::Button(Button::Close),
        Region::Joystick,
        Region::ResizeHandle,
        Region::Outside,
    ] {
        assert_eq!(window.down(0, region), None, "{region:?}");
        assert_eq!(window.model.menu_pressed(), None);
    }
    assert_eq!(window.model.left_click(MENU), None);
    assert_eq!(window.model.left_click(VIEW), None);
}

#[test]
fn pressing_them_does_not_drag_the_window() {
    for new in [Window::racing, Window::action_rpg] {
        let window = new();
        assert_eq!(window.model.hit(MENU), HitKind::Client);
        assert_eq!(window.model.hit(VIEW), HitKind::Client);
        assert_eq!(window.model.hit(Region::DragArea), HitKind::Caption);
    }
}

#[test]
fn a_freeze_outside_joystick_mode_makes_the_watchdog_end_the_app() {
    // Ending it unplugs the controller, whatever was held.
    let mut watch = Watch::default();
    watch.hear(Heard::Message(Message::Beat(Mode::Normal)));
    assert_eq!(watch.hear(Heard::Silence), Action::Hung(Mode::Normal));
}

#[test]
fn at_the_smallest_size_more_than_a_button_of_bar_is_left_to_drag() {
    let pad = PadSettings::default().pad(PadSize::TYPICAL);
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
        for layout in [Layout::new(0.0, scale), Layout::pad(pad, 0.0, scale)] {
            let view = layout.button_rect(Button::View);
            let opacity = layout.button_rect(Button::Opacity);
            assert_eq!(layout.button_rect(Button::Menu).left, 0);
            assert_eq!(layout.button_rect(Button::Menu).right, view.left);
            let free = (opacity.left - view.right) as f32 / scale;
            assert!(free >= 38.0, "{free} at scale {scale}");
            assert_eq!(layout.region_at(view.right, 0), Region::DragArea);
            assert_eq!(layout.region_at(opacity.left - 1, 0), Region::DragArea);
        }
    }
}
