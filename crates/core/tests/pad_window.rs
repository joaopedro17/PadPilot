//! The window in the shape of the touchpad, for action RPGs.

use padpilot_core::fingers::{Area, ButtonLine, Finger, Job, MAX_BUTTONS, Phase, Side};
use padpilot_core::gamepad::PadButton;
use padpilot_core::overlay::layout::{Layout, Pad, Region};
use padpilot_core::overlay::model::Mode;
use padpilot_core::overlay::paint::{Canvas, Light, Painter, Touches, paint};
use padpilot_core::stick::{Deflection, Point};
use padpilot_core::touchpad::PadSize;

const SIZE: PadSize = PadSize {
    width_mm: 120.0,
    height_mm: 75.0,
};
const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

fn pad(side: Side) -> Pad {
    Pad {
        size: SIZE,
        places: ButtonLine {
            side,
            buttons: 6,
            width_mm: 16.0,
            bigger: None,
        }
        .places(SIZE),
        labels: PadButton::DEFAULT_LINE,
    }
}

fn layout(side: Side) -> Layout {
    Layout::pad(pad(side), 360.0, 1.0)
}

fn finger(job: Job, phase: Phase, x: f32, y: f32) -> Finger {
    Finger {
        id: 0,
        job,
        phase,
        at: Point { x, y },
    }
}

// ---- layout ----

#[test]
fn the_window_has_the_proportions_of_the_touchpad() {
    let l = layout(Side::Left);
    assert_eq!((l.width(), l.height()), (360, 32 + 225));
    let doubled = Layout::pad(pad(Side::Left), 360.0, 2.0);
    assert_eq!((doubled.width(), doubled.height()), (720, 64 + 450));
}

#[test]
fn a_touchpad_with_odd_proportions_still_gives_a_usable_window() {
    let area = |width_mm, height_mm| {
        let mut odd = pad(Side::Left);
        odd.size = PadSize {
            width_mm,
            height_mm,
        };
        let l = Layout::pad(odd, 300.0, 1.0);
        l.height() - l.title_bar_height()
    };
    assert_eq!(area(100.0, 1.0), 120);
    assert_eq!(area(100.0, 900.0), 300);
    assert_eq!(area(0.0, 0.0), 180);
}

#[test]
fn the_pad_never_gets_smaller_than_its_minimum() {
    assert_eq!(Layout::pad(pad(Side::Left), 10.0, 1.0).width(), 240);
    assert_eq!(Layout::pad(pad(Side::Left), f32::NAN, 1.0).width(), 240);
    assert_eq!(layout(Side::Left).size_after_scroll(-30.0), 240.0);
}

#[test]
fn resizing_and_rescaling_keep_the_shape() {
    let start = layout(Side::Left);
    assert_eq!(
        start.resized(480.0),
        Layout::pad(pad(Side::Left), 480.0, 1.0)
    );
    assert_eq!(
        start.rescaled(1.5),
        Layout::pad(pad(Side::Left), 360.0, 1.5)
    );
    let joystick = Layout::new(240.0, 1.0);
    assert_eq!(joystick.resized(300.0), Layout::new(300.0, 1.0));
    assert_eq!(joystick.rescaled(2.0), Layout::new(240.0, 2.0));
}

#[test]
fn dragging_the_corner_follows_the_farther_direction() {
    let l = Layout::pad(pad(Side::Left), 360.0, 1.25);
    let bar = l.title_bar_height();
    assert!((l.size_for_corner(600, bar + 10) - 480.0).abs() < 1e-3);
    // 375 pixels of height go with 600 of width.
    assert!((l.size_for_corner(10, bar + 375) - 480.0).abs() < 1e-3);
}

#[test]
fn the_largest_size_fits_the_screen_both_ways() {
    let l = Layout::pad(pad(Side::Left), 360.0, 2.0);
    assert!((l.largest_size(1000, 5000) - 500.0).abs() < 1e-3);
    // 64 pixels go to the title bar, 625 to the pad: 1000 wide.
    assert!((l.largest_size(5000, 689) - 500.0).abs() < 1e-3);
    assert_eq!(Layout::new(240.0, 1.0).largest_size(1000, 732), 700.0);
}

#[test]
fn the_whole_pad_takes_the_right_click_except_its_round_corners() {
    let l = layout(Side::Left);
    for (x, y) in [(4, 140), (180, 36), (355, 140), (180, 252), (12, 44)] {
        assert_eq!(l.region_at(x, y), Region::Joystick, "({x}, {y})");
    }
    for (x, y) in [(0, 32), (359, 32), (0, 256), (0, 140), (180, 32)] {
        assert_eq!(l.region_at(x, y), Region::Outside, "({x}, {y})");
    }
    assert_eq!(l.region_at(100, 5), Region::DragArea);
    assert_eq!(l.region_at(350, 247), Region::ResizeHandle);
}

#[test]
fn the_cursor_lock_covers_most_of_the_pad_and_nothing_else() {
    for width in [240.0, 360.0, 700.0] {
        for scale in [1.0, 1.25, 2.0] {
            for height_mm in [40.0, 75.0, 120.0] {
                let mut shape = pad(Side::Left);
                shape.size.height_mm = height_mm;
                let l = Layout::pad(shape, width, scale);
                let cage = l.cursor_cage();
                assert!(cage.right - cage.left > l.width() * 3 / 4);
                assert!(cage.bottom > cage.top + 20);
                for x in [cage.left, cage.right - 1] {
                    for y in [cage.top, cage.bottom - 1] {
                        assert_eq!(l.region_at(x, y), Region::Joystick, "({x}, {y})");
                    }
                }
            }
        }
    }
}

#[test]
fn every_button_is_where_its_finger_area_is() {
    for side in SIDES {
        let line = pad(side).places;
        for button in 0..line.count() {
            let rect = line.rect(button).unwrap();
            let (left, top) = (rect.left + 0.01, rect.top + 0.01);
            let (right, bottom) = (rect.right - 0.01, rect.bottom - 0.01);
            for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
                assert_eq!(
                    line.area_at(Point { x, y }, SIZE),
                    Area::Button(button),
                    "{side:?} {button}"
                );
            }
        }
    }
}

#[test]
fn a_button_covers_its_share_of_the_line() {
    let rect = |side: Side, button| {
        let r = pad(side).places.rect(button).unwrap();
        [r.left, r.top, r.right, r.bottom]
    };
    assert_eq!(rect(Side::Left, 1), [0.0, 12.5, 16.0, 25.0]);
    assert_eq!(rect(Side::Right, 0), [104.0, 0.0, 120.0, 12.5]);
    assert_eq!(rect(Side::Top, 5), [100.0, 0.0, 120.0, 16.0]);
    assert_eq!(rect(Side::Bottom, 2), [40.0, 59.0, 60.0, 75.0]);
}

#[test]
fn the_edge_and_the_corners_follow_display_scaling() {
    // At 200%: 4 pixels of margin, then corners with a radius of 24.
    let l = Layout::pad(pad(Side::Left), 360.0, 2.0);
    let middle = 64 + 225;
    assert_eq!(l.region_at(3, middle), Region::Outside);
    assert_eq!(l.region_at(4, middle), Region::Joystick);
    assert_eq!(l.region_at(9, 64 + 9), Region::Outside);
    assert_eq!(l.region_at(12, 64 + 12), Region::Joystick);
}

#[test]
fn the_cursor_lock_stops_a_pixel_short_of_the_resize_handle() {
    let l = layout(Side::Left);
    let (cage, grip) = (l.cursor_cage(), l.grip_rect());
    assert_eq!(cage.right, grip.left - 1);
    assert!(cage.bottom < grip.top);
}

// ---- paint ----

struct Image {
    width: usize,
    pixels: Vec<u32>,
}

impl Image {
    fn at(&self, x: usize, y: usize) -> [u32; 4] {
        let p = self.pixels[y * self.width + x];
        [p >> 24, (p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF]
    }

    fn is_blue(&self, x: usize, y: usize) -> bool {
        let [_, r, _, b] = self.at(x, y);
        b > r + 60
    }
}

/// The fingers, with the buttons they are on pressed.
fn touches(fingers: &[Finger]) -> Touches<'_> {
    let mut touches = Touches {
        fingers,
        ..Touches::default()
    };
    for finger in fingers {
        if let Job::Button(button) = finger.job
            && finger.phase != Phase::Lifted
        {
            touches.buttons[button] = Light::Pressed;
        }
    }
    touches
}

fn render(layout: &Layout, mode: Mode, fingers: &[Finger]) -> Image {
    render_running(layout, mode, Deflection::NEUTRAL, &touches(fingers))
}

fn render_running(layout: &Layout, mode: Mode, knob: Deflection, touches: &Touches) -> Image {
    let (width, height) = (layout.width() as usize, layout.height() as usize);
    let mut pixels = vec![0xDEADBEEF; width * height];
    let mut canvas = Canvas {
        width,
        height,
        pixels: &mut pixels,
    };
    paint(&mut canvas, layout, mode, knob, touches);
    Image { width, pixels }
}

/// A point on each button of the line on the left, away from its label.
fn on_button(button: usize) -> (usize, usize) {
    (12, 32 + (225 * button) / 6 + 10)
}

#[test]
fn the_pad_is_solid_and_its_corners_are_transparent() {
    let image = render(&layout(Side::Left), Mode::Normal, &[]);
    assert_eq!(image.at(200, 140)[0], 255);
    assert_eq!(image.at(12, 140)[0], 255);
    assert_eq!(image.at(0, 32), [0; 4]);
    assert_eq!(image.at(0, 256), [0; 4]);
}

#[test]
fn joystick_mode_lights_the_border() {
    let l = layout(Side::Left);
    let edge = (180, 32 + 3);
    assert!(render(&l, Mode::Joystick, &[]).is_blue(edge.0, edge.1));
    assert!(!render(&l, Mode::Normal, &[]).is_blue(edge.0, edge.1));
}

#[test]
fn only_the_pressed_button_lights_up() {
    let l = layout(Side::Left);
    let pressed = finger(Job::Button(2), Phase::Down, 60.0, 40.0);
    let image = render(&l, Mode::Joystick, &[pressed]);
    for button in 0..6 {
        let (x, y) = on_button(button);
        assert_eq!(image.is_blue(x, y), button == 2, "button {button}");
    }
    let lifted = finger(Job::Button(2), Phase::Lifted, 60.0, 40.0);
    assert!(render(&l, Mode::Joystick, &[lifted]).pixels == render(&l, Mode::Joystick, &[]).pixels);
}

#[test]
fn a_button_about_to_be_pressed_is_only_outlined() {
    let l = layout(Side::Left);
    let mut aimed = Touches::default();
    aimed.buttons[2] = Light::Aimed;
    let image = render_running(&l, Mode::Joystick, Deflection::NEUTRAL, &aimed);
    let (x, y) = on_button(2);
    assert!(!image.is_blue(x, y));
    // Its left edge: 2 of margin, 4 of border and 1.5 of gap.
    assert!(image.is_blue(8, y + 8));
    assert!(!render(&l, Mode::Joystick, &[]).is_blue(8, y + 8));
}

#[test]
fn the_pad_shows_where_the_character_runs_and_how_hard() {
    let l = layout(Side::Left);
    let run = |x, y| {
        let knob = Deflection::new(x, y);
        render_running(&l, Mode::Joystick, knob, &Touches::default())
    };
    // The middle of the character area: 16 of 120 mm go to the line.
    let (x, y) = (203, 144);
    let still = run(0.0, 0.0);
    assert!(!still.is_blue(x + 20, y));
    let right = run(0.5, 0.0);
    assert!(right.is_blue(x + 20, y) && !right.is_blue(x - 20, y));
    assert!(!right.is_blue(x + 50, y));
    assert!(run(1.0, 0.0).is_blue(x + 50, y));
    // Up on the stick is up on the screen.
    let up = run(0.0, 0.5);
    assert!(up.is_blue(x, y - 20) && !up.is_blue(x, y + 20));
}

#[test]
fn a_dot_shows_where_each_finger_is() {
    let l = layout(Side::Left);
    let empty = render(&l, Mode::Joystick, &[]);
    let fingers = [
        finger(Job::Character, Phase::Down, 60.0, 37.5),
        finger(Job::Ignored, Phase::Landed, 100.0, 60.0),
    ];
    let image = render(&l, Mode::Joystick, &fingers);
    let brightness = |i: &Image, x, y| i.at(x, y)[1..].iter().sum::<u32>();
    for (x, y) in [(180, 144), (299, 211)] {
        assert!(brightness(&image, x, y) > brightness(&empty, x, y) + 100);
    }
    assert_eq!(image.at(240, 60), empty.at(240, 60));
    // The finger that does nothing is dimmer.
    assert!(brightness(&image, 180, 144) > brightness(&image, 299, 211) + 100);
}

#[test]
fn every_button_shows_its_own_label() {
    let blank_line = |labels| {
        let mut shape = pad(Side::Left);
        shape.labels = labels;
        render(&Layout::pad(shape, 360.0, 1.0), Mode::Normal, &[]).pixels
    };
    for (i, one) in PadButton::ALL.into_iter().enumerate() {
        for other in &PadButton::ALL[i + 1..] {
            assert!(
                blank_line([one; MAX_BUTTONS]) != blank_line([*other; MAX_BUTTONS]),
                "{one:?} {other:?}"
            );
        }
    }
}

#[test]
fn the_resize_handle_is_drawn_only_in_normal_mode() {
    let l = layout(Side::Left);
    let bright = |mode| {
        let image = render(&l, mode, &[]);
        (340..354)
            .flat_map(|x| (237..251).map(move |y| (x, y)))
            .filter(|&(x, y)| image.at(x, y)[1] > 100)
            .count()
    };
    assert!(bright(Mode::Normal) > 10);
    assert_eq!(bright(Mode::Joystick), 0);
}

#[test]
fn colors_never_exceed_their_alpha() {
    let fingers = [finger(Job::Button(0), Phase::Down, 1.0, 1.0)];
    for pixel in render(&layout(Side::Left), Mode::Joystick, &fingers).pixels {
        let alpha = pixel >> 24;
        assert!(
            [16, 8, 0]
                .iter()
                .all(|shift| (pixel >> shift) & 0xFF <= alpha)
        );
    }
}

#[test]
fn the_reused_painter_draws_exactly_what_a_fresh_paint_draws() {
    let frames: [(Mode, Vec<Finger>); 6] = [
        (Mode::Normal, vec![]),
        (
            Mode::Joystick,
            vec![
                finger(Job::Character, Phase::Landed, 60.0, 30.0),
                finger(Job::Button(1), Phase::Landed, 3.0, 20.0),
            ],
        ),
        (
            Mode::Joystick,
            vec![
                finger(Job::Character, Phase::Down, 0.0, 0.0),
                finger(Job::Button(1), Phase::Lifted, 3.0, 20.0),
                finger(Job::Button(5), Phase::Down, 120.0, 75.0),
            ],
        ),
        (
            Mode::Joystick,
            vec![finger(Job::Ignored, Phase::Down, 500.0, -90.0)],
        ),
        (Mode::Joystick, vec![]),
        (Mode::Normal, vec![]),
    ];
    for side in SIDES {
        for scale in [1.0, 1.25] {
            let l = Layout::pad(pad(side), 300.0, scale);
            let mut painter = Painter::new(l);
            let (width, height) = (l.width() as usize, l.height() as usize);
            let mut reused = vec![0xDEADBEEF; width * height];
            for (mode, fingers) in &frames {
                let mut canvas = Canvas {
                    width,
                    height,
                    pixels: &mut reused,
                };
                let knob = Deflection::new(fingers.len() as f32 * 0.5, -0.4 * scale);
                let mut touches = touches(fingers);
                touches.buttons[4] = Light::Aimed;
                painter.paint(&mut canvas, *mode, knob, &touches);
                let fresh = render_running(&l, *mode, knob, &touches).pixels;
                assert!(reused == fresh, "{side:?} {scale} {mode:?} {fingers:?}");
            }
        }
    }
}
