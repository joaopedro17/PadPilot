use padpilot_core::action_rpg::{GameType, PadSettings, Placement, Press};
use padpilot_core::config::{Config, TEMPLATE};
use padpilot_core::fingers::{Area, MAX_BUTTONS, PadRect, Side};
use padpilot_core::free_buttons::{FreeButton, FreeButtons};
use padpilot_core::gamepad::PadButton;
use padpilot_core::stick::{LiftBehavior, Point, StickSettings};
use padpilot_core::touchpad::PadSize;

const SIZE: PadSize = PadSize {
    width_mm: 120.0,
    height_mm: 60.0,
};

fn labels(buttons: usize) -> Vec<PadButton> {
    let settings = PadSettings {
        // The long edge has room for all of them.
        side: Side::Top,
        buttons,
        ..PadSettings::default()
    };
    let pad = settings.pad(SIZE);
    assert_eq!(pad.places.count(), buttons);
    pad.labels[..buttons].to_vec()
}

fn button(action: PadButton, left: f32, top: f32, width: f32, height: f32) -> FreeButton {
    let place = PadRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    };
    FreeButton {
        action,
        place: place.rounded(),
    }
}

fn free() -> FreeButtons {
    FreeButtons::new(&[
        button(PadButton::A, 0.0, 0.0, 20.3, 10.0),
        button(PadButton::DpadLeft, 100.1, 45.7, 14.0, 14.0),
        button(PadButton::Rt, 20.3, 0.0, 8.0, 30.0),
    ])
    .unwrap()
}

fn changed() -> Config {
    Config {
        game_type: GameType::ActionRpg,
        action_rpg: PadSettings {
            placement: Placement::Free,
            free: Some(free()),
            side: Side::Bottom,
            buttons: 4,
            line_width_mm: 22.5,
            bigger_a: true,
            press: Press::SlideAndLift,
            stick: StickSettings::new(LiftBehavior::HoldPosition, 4.5, 0.12)
                .unwrap()
                .with_acceleration(0.35)
                .unwrap(),
            actions: [
                PadButton::Lb,
                PadButton::Lt,
                PadButton::Rt,
                PadButton::DpadUp,
                PadButton::DpadRight,
                PadButton::DpadDown,
                PadButton::A,
                PadButton::B,
                PadButton::X,
                PadButton::Y,
            ],
        },
        ..Config::default()
    }
}

#[test]
fn a_settings_file_from_before_action_rpg_stays_on_racing() {
    let config = Config::parse("[stick]\nfull_travel_mm = 10.0\n[log]\nlevel = \"debug\"\n");
    let config = config.unwrap();
    assert_eq!(config.game_type, GameType::Racing);
    assert_eq!(config.action_rpg, PadSettings::default());
}

#[test]
fn the_defaults_are_six_equal_buttons_on_the_left() {
    let settings = PadSettings::default();
    assert_eq!((settings.side, settings.buttons), (Side::Left, 6));
    assert_eq!(settings.line_width_mm, 16.0);
    assert!(!settings.bigger_a);
    assert_eq!(settings.press, Press::Tap);
    assert_eq!(settings.stick, StickSettings::default());
}

#[test]
fn every_choice_reads_back_from_the_template_and_from_an_old_file() {
    for file in [TEMPLATE, "# my notes\n[stick]\nfull_travel_mm = 9\n"] {
        let text = changed().write_into(file);
        assert_eq!(Config::parse(&text).unwrap(), changed(), "{text}");
        assert!(text.starts_with(&file[..10]), "{text}");
    }
    for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
        for press in [Press::Tap, Press::DoubleTap, Press::SlideAndLift] {
            let mut config = changed();
            config.action_rpg.side = side;
            config.action_rpg.press = press;
            let text = config.write_into(TEMPLATE);
            assert_eq!(Config::parse(&text).unwrap(), config);
        }
    }
    for button in PadButton::ALL {
        let mut config = changed();
        config.action_rpg.actions = [button; MAX_BUTTONS];
        let text = config.write_into(TEMPLATE);
        assert_eq!(Config::parse(&text).unwrap(), config, "{button:?}");
    }
}

#[test]
fn impossible_values_are_rejected_by_name() {
    for (setting, bad) in [
        ("buttons", "2"),
        ("buttons", "11"),
        ("line_width_mm", "9"),
        ("line_width_mm", "31"),
        ("line_width_mm", "nan"),
        ("side", "\"middle\""),
        ("placement", "\"circle\""),
        ("free", "[]"),
        ("full_travel_mm", "0"),
        ("dead_zone", "1"),
        ("acceleration", "1.5"),
        ("acceleration", "-1"),
        ("press", "\"shake\""),
        ("actions", "[\"a\"]"),
        (
            "actions",
            "[\"a\", \"b\", \"x\", \"y\", \"rb\", \"lb\", \"lt\"]",
        ),
        ("actions", "[\"a\", \"b\", \"x\", \"y\", \"rb\", \"jump\"]"),
    ] {
        let err = Config::parse(&format!("[action_rpg]\n{setting} = {bad}\n")).unwrap_err();
        assert!(
            err.to_string().contains(setting),
            "{setting} = {bad}: {err}"
        );
    }
    assert!(Config::parse("[game]\ntype = \"chess\"\n").is_err());
}

#[test]
fn fewer_buttons_keep_the_ones_in_the_middle() {
    use PadButton::*;
    assert_eq!(
        labels(10),
        [DpadRight, Lb, Rb, X, A, B, DpadLeft, Y, Rt, Lt]
    );
    assert_eq!(labels(9), [Lb, Rb, X, A, B, DpadLeft, Y, Rt, Lt]);
    assert_eq!(labels(8), [Lb, Rb, X, A, B, DpadLeft, Y, Rt]);
    assert_eq!(labels(7), [Rb, X, A, B, DpadLeft, Y, Rt]);
    assert_eq!(labels(6), [Rb, X, A, B, DpadLeft, Y]);
    assert_eq!(labels(5), [X, A, B, DpadLeft, Y]);
    assert_eq!(labels(4), [X, A, B, DpadLeft]);
    assert_eq!(labels(3), [A, B, DpadLeft]);
}

#[test]
fn assigning_changes_the_button_that_is_shown() {
    let mut settings = PadSettings {
        buttons: 3,
        ..PadSettings::default()
    };
    settings.assign(2, PadButton::Lt, SIZE);
    let pad = settings.pad(SIZE);
    assert_eq!(pad.labels[..3], [PadButton::A, PadButton::B, PadButton::Lt]);
    settings.assign(9, PadButton::Rt, SIZE);
    assert_eq!(settings.pad(SIZE), pad);
    settings.assign(0, PadButton::Lb, SIZE);
    assert_eq!(settings.pad(SIZE).labels[0], PadButton::Lb);
}

#[test]
fn assigning_an_action_already_on_the_line_swaps_the_two() {
    let mut settings = PadSettings::default();
    settings.assign(0, PadButton::A, SIZE);
    use PadButton::*;
    let shown = |settings: &PadSettings| settings.pad(SIZE).labels[..6].to_vec();
    assert_eq!(shown(&settings), [A, X, Rb, B, DpadLeft, Y]);
    settings.assign(0, PadButton::A, SIZE);
    assert_eq!(shown(&settings), [A, X, Rb, B, DpadLeft, Y]);
}

#[test]
fn a_bigger_a_takes_more_of_the_line() {
    let mut settings = PadSettings {
        bigger_a: true,
        ..PadSettings::default()
    };
    let length = |settings: &PadSettings, button| {
        let pad = settings.pad(SIZE);
        let rect = pad.places.rect(button).unwrap();
        rect.bottom - rect.top
    };
    // A is third. It counts as 1.6 of the others: 60 mm / 6.6.
    assert!((length(&settings, 2) - 1.6 * 60.0 / 6.6).abs() < 1e-3);
    for other in [0, 1, 3, 4, 5] {
        assert!((length(&settings, other) - 60.0 / 6.6).abs() < 1e-3);
    }
    let total: f32 = (0..6).map(|button| length(&settings, button)).sum();
    assert!((total - 60.0).abs() < 1e-3);

    let line = settings.pad(SIZE).places;
    for button in 0..6 {
        let rect = line.rect(button).unwrap();
        for y in [rect.top + 0.01, rect.bottom - 0.01] {
            let area = line.area_at(Point { x: 5.0, y }, SIZE);
            assert_eq!(area, Area::Button(button), "{y}");
        }
    }

    // It follows A, and does nothing when no button is A.
    settings.assign(0, PadButton::A, SIZE);
    assert!(length(&settings, 0) > 14.0);
    settings.assign(0, PadButton::Lt, SIZE);
    assert!((length(&settings, 0) - 10.0).abs() < 1e-3);
}

#[test]
fn settings_from_before_the_plain_names_still_work() {
    let old = "[action_rpg]\nbigger_attack = true\n\
               actions = [\"life\", \"x\", \"a\", \"b\", \"rb\", \"y\"]\n";
    let config = Config::parse(old).unwrap();
    assert!(config.action_rpg.bigger_a);
    assert_eq!(config.action_rpg.pad(SIZE).labels[0], PadButton::DpadLeft);
    let text = config.write_into(old);
    assert_eq!(Config::parse(&text).unwrap(), config);
    assert!(!text.contains("life") && !text.contains("attack"), "{text}");
}

#[test]
fn a_file_with_six_actions_keeps_them_and_gets_four_new_ones() {
    use PadButton::*;
    // From before there could be ten.
    let old = "[action_rpg]\nbuttons = 6\n\
               actions = [\"rb\", \"x\", \"a\", \"rt\", \"dpad_left\", \"lb\"]\n";
    let mut config = Config::parse(old).unwrap();
    assert_eq!(
        config.action_rpg.pad(SIZE).labels[..6],
        [Rb, X, A, Rt, DpadLeft, Lb]
    );
    // What the four usually do, unless one of the six already does it.
    assert_eq!(
        config.action_rpg.actions,
        [DpadRight, B, Rb, X, A, Rt, DpadLeft, Lb, Y, Lt]
    );
    config.action_rpg.buttons = 10;
    let text = config.write_into(old);
    assert_eq!(Config::parse(&text).unwrap(), config);
}

#[test]
fn a_line_has_no_more_buttons_than_a_finger_can_hit() {
    let count = |side, bigger_a, buttons| {
        let settings = PadSettings {
            side,
            bigger_a,
            buttons,
            ..PadSettings::default()
        };
        let count = settings.pad(SIZE).places.count();
        assert_eq!(count, buttons.min(settings.most_in_line(SIZE)));
        count
    };
    // 60 mm high and 120 mm wide, 8 mm for each.
    assert_eq!(count(Side::Left, false, 10), 7);
    assert_eq!(count(Side::Right, true, 10), 6);
    assert_eq!(count(Side::Left, false, 5), 5);
    assert_eq!(count(Side::Top, false, 10), 10);
    assert_eq!(count(Side::Bottom, true, 10), 10);
    let tiny = PadSize {
        width_mm: 20.0,
        height_mm: 10.0,
    };
    assert_eq!(PadSettings::default().most_in_line(tiny), 3);
    let exact = PadSize {
        width_mm: 120.0,
        height_mm: 64.0,
    };
    assert_eq!(PadSettings::default().most_in_line(exact), 8);
}
