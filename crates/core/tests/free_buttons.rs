//! Buttons the user puts anywhere on the touchpad.

use padpilot_core::action_rpg::{PadSettings, Placement};
use padpilot_core::fingers::{Area, MAX_BUTTONS, PadRect, Side};
use padpilot_core::free_buttons::{FreeButton, FreeButtons};
use padpilot_core::gamepad::PadButton::{self, *};
use padpilot_core::stick::Point;
use padpilot_core::touchpad::PadSize;

const SIZE: PadSize = PadSize {
    width_mm: 120.0,
    height_mm: 60.0,
};

fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn square(action: PadButton, left: f32, top: f32, side: f32) -> FreeButton {
    let place = PadRect {
        left,
        top,
        right: left + side,
        bottom: top + side,
    };
    FreeButton { action, place }
}

/// Three buttons of 10 mm in the top left corner, side by side.
fn three() -> FreeButtons {
    FreeButtons::new(&[
        square(A, 0.0, 0.0, 10.0),
        square(B, 10.0, 0.0, 10.0),
        square(X, 20.0, 0.0, 10.0),
    ])
    .unwrap()
}

fn corner(free: &FreeButtons, button: usize) -> (f32, f32) {
    let place = free.all()[button].place;
    (place.left, place.top)
}

#[test]
fn free_buttons_start_exactly_where_the_line_has_them() {
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        let mut settings = PadSettings {
            side,
            buttons: 4,
            ..PadSettings::default()
        };
        let line = settings.pad(SIZE);
        settings.placement = Placement::Free;
        assert_eq!(settings.free, None);
        let free = settings.pad(SIZE);
        assert_eq!(free.places, line.places, "{side:?}");
        assert_eq!(free.labels[..4], line.labels[..4]);
    }
}

#[test]
fn a_moved_button_is_pressed_where_it_is_now() {
    let mut settings = PadSettings {
        placement: Placement::Free,
        free: Some(three()),
        ..PadSettings::default()
    };
    let mut free = settings.free_buttons(SIZE);
    assert!(free.move_to(1, at(80.0, 40.0), SIZE));
    settings.free = Some(free);
    let places = settings.pad(SIZE).places;
    assert_eq!(places.area_at(at(15.0, 5.0), SIZE), Area::Character);
    for (x, y) in [(75.0, 35.0), (84.9, 44.9)] {
        assert_eq!(places.area_at(at(x, y), SIZE), Area::Button(1));
    }
    for (x, y) in [(74.9, 40.0), (85.0, 40.0), (80.0, 34.9), (80.0, 45.0)] {
        assert_eq!(places.area_at(at(x, y), SIZE), Area::Character);
    }
    // The line is kept for later.
    settings.placement = Placement::Line;
    assert_eq!(settings.pad(SIZE), PadSettings::default().pad(SIZE));
}

#[test]
fn a_button_stays_on_the_touchpad() {
    let mut free = three();
    assert!(free.move_to(2, at(200.0, 200.0), SIZE));
    assert_eq!(corner(&free, 2), (110.0, 50.0));
    assert!(free.move_to(2, at(-5.0, 59.0), SIZE));
    assert_eq!(corner(&free, 2), (0.0, 50.0));
    assert!(free.move_to(2, at(60.0, -9.0), SIZE));
    assert_eq!(corner(&free, 2), (55.0, 0.0));
}

#[test]
fn buttons_never_lie_on_top_of_each_other() {
    let mut free = three();
    assert!(!free.move_to(2, at(16.0, 14.9), SIZE));
    assert_eq!(free, three());
    // Touching is fine.
    assert!(free.move_to(2, at(16.0, 15.0), SIZE));
    // Growing into a neighbor is not.
    let before = free;
    assert!(!free.resize(0, 14.0, 10.0, SIZE));
    assert_eq!(free, before);
}

#[test]
fn a_button_grows_and_shrinks_around_its_center() {
    let mut free = three();
    assert!(free.move_to(0, at(60.0, 30.0), SIZE));
    assert!(free.resize(0, 20.0, 8.0, SIZE));
    let place = free.all()[0].place;
    let expected = PadRect {
        left: 50.0,
        top: 26.0,
        right: 70.0,
        bottom: 34.0,
    };
    assert_eq!(place, expected);
    // Never too small to hit.
    assert!(free.resize(0, 1.0, 1.0, SIZE));
    let place = free.all()[0].place;
    assert_eq!((place.width(), place.height()), (8.0, 8.0));
    // At an edge it grows inwards.
    assert!(free.move_to(0, at(0.0, 60.0), SIZE));
    assert!(free.resize(0, 20.0, 20.0, SIZE));
    let place = free.all()[0].place;
    assert_eq!((place.left, place.bottom), (0.0, 60.0));
    assert_eq!((place.width(), place.height()), (20.0, 20.0));
}

#[test]
fn room_to_run_and_to_leave_always_stays_free() {
    let mut free = three();
    assert!(free.move_to(0, at(80.0, 40.0), SIZE));
    // 40 mm stay free on the left of it.
    assert!(free.resize(0, 80.0, 41.0, SIZE));
    let room = free.places(SIZE).room();
    assert_eq!((room.left, room.right), (0.0, 40.0));
    assert_eq!((room.top, room.bottom), (10.0, 60.0));
    // One less is not enough.
    let before = free;
    assert!(!free.move_to(0, at(79.0, 40.0), SIZE));
    assert_eq!(free, before);
    assert!(free.places(SIZE).has_room(40.0, 50.0));
    assert!(!free.places(SIZE).has_room(40.0, 50.1));
    assert!(!free.places(SIZE).has_room(121.0, 1.0));
    assert!(!free.places(SIZE).has_room(1.0, 61.0));
}

#[test]
fn a_touchpad_without_enough_room_still_lets_buttons_change() {
    let small = PadSize {
        width_mm: 60.0,
        height_mm: 28.0,
    };
    let mut free = three();
    assert!(free.move_to(2, at(50.0, 20.0), small));
}

#[test]
fn an_added_button_finds_room_at_an_edge_and_does_something_new() {
    let mut free = three();
    for count in 4..=MAX_BUTTONS {
        assert!(free.add(SIZE));
        let added = free.all()[count - 1];
        assert_eq!(free.all().len(), count);
        let place = added.place;
        assert_eq!((place.width(), place.height()), (14.0, 14.0));
        let at_edge = place.left == 0.0
            || place.top == 0.0
            || place.right == SIZE.width_mm
            || place.bottom == SIZE.height_mm;
        assert!(at_edge, "{place:?}");
        for other in &free.all()[..count - 1] {
            assert_ne!(other.action, added.action);
            assert!(!other.place.overlaps(&place));
        }
    }
    let full = free;
    assert!(!free.add(SIZE));
    assert_eq!(free, full);
    let tiny = PadSize {
        width_mm: 30.0,
        height_mm: 12.0,
    };
    let mut free = three();
    assert!(!free.add(tiny));
    assert_eq!(free, three());
}

#[test]
fn removing_a_button_leaves_the_others_where_they_are() {
    let mut free = three();
    assert!(!free.remove(0));
    assert!(free.add(SIZE));
    let last = free.all()[3];
    assert!(!free.remove(4));
    assert!(free.remove(1));
    let actions: Vec<_> = free.all().iter().map(|button| button.action).collect();
    assert_eq!(actions, [A, X, last.action]);
    assert_eq!(corner(&free, 1), (20.0, 0.0));
}

#[test]
fn each_free_button_does_what_the_user_chose() {
    let mut settings = PadSettings {
        placement: Placement::Free,
        free: Some(three()),
        ..PadSettings::default()
    };
    settings.assign(2, Lt, SIZE);
    assert_eq!(settings.pad(SIZE).labels[..3], [A, B, Lt]);
    settings.assign(0, B, SIZE);
    assert_eq!(settings.pad(SIZE).labels[..3], [B, A, Lt]);
    settings.assign(5, Y, SIZE);
    assert_eq!(settings.pad(SIZE).labels[..3], [B, A, Lt]);
    assert_eq!(settings.actions, PadButton::DEFAULT_LINE);
}

#[test]
fn impossible_buttons_are_turned_down() {
    let far = square(Y, 60.0, 30.0, 10.0);
    let with = |button| FreeButtons::new(&[far, square(A, 0.0, 0.0, 10.0), button]);
    assert!(with(square(B, 10.0, 0.0, 10.0)).is_ok());
    for bad in [
        square(B, 9.0, 0.0, 10.0),
        square(B, 55.0, 25.0, 10.0),
        square(B, 20.0, 0.0, 7.9),
        square(B, 20.0, 0.0, 81.0),
        square(B, 20.0, -1.0, 10.0),
        square(B, -1.0, 20.0, 10.0),
        square(B, f32::NAN, 0.0, 10.0),
    ] {
        assert!(with(bad).is_err(), "{bad:?}");
    }
    assert!(FreeButtons::new(&[far]).is_err());
}

#[test]
fn on_a_smaller_touchpad_the_buttons_move_inside() {
    let free = FreeButtons::new(&[
        square(A, 110.0, 50.0, 10.0),
        square(B, 0.0, 0.0, 10.0),
        square(X, 20.0, 0.0, 10.0),
    ])
    .unwrap();
    let small = PadSize {
        width_mm: 90.05,
        height_mm: 50.0,
    };
    let place = free.places(small).rect(0).unwrap();
    assert_eq!((place.right, place.bottom), (90.0, 50.0));
    assert_eq!((place.width(), place.height()), (10.0, 10.0));
}

#[test]
fn another_touchpad_uses_the_places_as_they_are_drawn() {
    let places = three().places(SIZE);
    let double = PadSize {
        width_mm: 240.0,
        height_mm: 120.0,
    };
    assert_eq!(places.area_at(at(30.0, 10.0), double), Area::Button(1));
    assert_eq!(places.area_at(at(30.0, 21.0), double), Area::Character);
}

#[test]
fn every_change_can_be_saved_as_it_is() {
    use padpilot_core::config::{Config, TEMPLATE};
    let size = PadSize {
        width_mm: 122.754,
        height_mm: 75.836,
    };
    let mut config = Config::default();
    config.action_rpg.placement = Placement::Free;
    config.action_rpg.bigger_a = true;
    let mut free = config.action_rpg.free_buttons(size);
    for step in 0..60 {
        let step = step as f32;
        free.move_to(step as usize % 6, at(step * 1.937, step * 1.213), size);
        free.resize(
            step as usize % 5,
            8.0 + step * 0.37,
            30.0 - step * 0.41,
            size,
        );
        config.action_rpg.free = Some(free);
        let text = config.write_into(TEMPLATE);
        assert_eq!(Config::parse(&text).unwrap(), config, "{text}");
        assert!(text.starts_with(&TEMPLATE[..60]));
    }
    // Back to the line: nothing is left behind.
    let text = config.write_into(TEMPLATE);
    assert!(text.contains("free = ["));
    config.action_rpg.free = None;
    assert!(!config.write_into(&text).contains("free = ["));
}

#[test]
fn buttons_that_share_an_edge_do_not_overlap() {
    let middle = square(A, 10.0, 10.0, 10.0).place;
    for (left, top) in [(0.0, 10.0), (20.0, 10.0), (10.0, 0.0), (10.0, 20.0)] {
        assert!(!middle.overlaps(&square(B, left, top, 10.0).place));
        let nearer = |from: f32| from + (10.0 - from) * 0.1;
        let place = square(B, nearer(left), nearer(top), 10.0).place;
        assert!(middle.overlaps(&place), "{place:?}");
    }
}

#[test]
fn any_line_can_be_made_free_and_saved_keeping_the_file() {
    use padpilot_core::config::{Config, TEMPLATE};
    for height_mm in [55.3, 64.0, 75.836, 80.04] {
        let size = PadSize {
            width_mm: 122.754,
            height_mm,
        };
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            for buttons in 3..=MAX_BUTTONS {
                for bigger_a in [false, true] {
                    let mut config = Config::default();
                    let pad = &mut config.action_rpg;
                    (pad.side, pad.buttons, pad.bigger_a) = (side, buttons, bigger_a);
                    let free = pad.free_buttons(size);
                    pad.placement = Placement::Free;
                    pad.free = Some(free);
                    let mine = format!("# my notes\n{TEMPLATE}");
                    let text = config.write_into(&mine);
                    let read = Config::parse(&text);
                    assert_eq!(read.unwrap(), config, "{height_mm} {side:?} {buttons}");
                    assert!(text.starts_with("# my notes"), "{side:?} {buttons}");
                }
            }
        }
    }
}

#[test]
fn a_removed_button_is_forgotten() {
    let mut free = three();
    assert!(free.add(SIZE));
    assert_ne!(free, three());
    assert!(free.remove(3));
    assert_eq!(free, three());
}

#[test]
fn six_large_buttons_leave_room_for_four_more() {
    let size = PadSize {
        width_mm: 120.0,
        height_mm: 75.0,
    };
    let large = |action, left, top| {
        let place = PadRect {
            left,
            top,
            right: left + 20.0,
            bottom: top + 28.0,
        };
        FreeButton { action, place }
    };
    let mut free = FreeButtons::new(&[
        large(B, 0.0, 15.0),
        large(X, 0.0, 45.0),
        large(A, 20.0, 47.0),
        large(Y, 40.0, 47.0),
        large(DpadLeft, 60.0, 45.0),
        large(DpadRight, 75.0, 17.0),
    ])
    .unwrap();
    while free.add(size) {}
    assert_eq!(free.all().len(), MAX_BUTTONS);
    assert!(free.places(size).has_room(40.0, 30.0));
}
