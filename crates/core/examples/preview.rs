//! Renders the overlay to a PPM image, to judge the drawing without Windows:
//! `cargo run -p padpilot-core --example preview -- out.ppm [scale] [pad]`
//! Normal mode on the left, joystick mode on the right. With `pad`, the
//! touchpad shape, one row for each side.

use std::io::Write;

use padpilot_core::action_rpg::PadSettings;
use padpilot_core::fingers::{Finger, Job, Phase, Side};
use padpilot_core::overlay::layout::{DEFAULT_JOYSTICK_SIDE, DEFAULT_PAD_WIDTH, Layout, Shape};
use padpilot_core::overlay::model::Mode;
use padpilot_core::overlay::paint::{Canvas, Light, Touches, paint};
use padpilot_core::stick::{Deflection, Point};
use padpilot_core::touchpad::PadSize;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "preview.ppm".to_owned());
    let scale = args
        .next()
        .and_then(|scale| scale.parse().ok())
        .unwrap_or(1.0);

    let layouts = if args.next().as_deref() == Some("pad") {
        [Side::Left, Side::Right, Side::Top, Side::Bottom]
            .map(|side| {
                let settings = PadSettings {
                    side,
                    ..PadSettings::default()
                };
                let pad = settings.pad(PadSize::TYPICAL);
                Layout::pad(pad, DEFAULT_PAD_WIDTH, scale)
            })
            .to_vec()
    } else {
        vec![Layout::new(DEFAULT_JOYSTICK_SIDE, scale)]
    };
    let (width, height) = (layouts[0].width() as usize, layouts[0].height() as usize);

    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    write!(out, "P6 {} {} 255 ", width * 2, height * layouts.len())?;
    for layout in &layouts {
        write_row(&mut out, layout)?;
    }
    Ok(())
}

fn write_row(out: &mut impl Write, layout: &Layout) -> std::io::Result<()> {
    let finger = |id, job, x, y| Finger {
        id,
        job,
        phase: Phase::Down,
        at: Point { x, y },
    };
    // The third button is pressed, whatever the side.
    let button = match layout.shape() {
        Shape::Pad(pad) => {
            let rect = pad.places.rect(2).unwrap_or_default();
            ((rect.left + rect.right) / 2.0, rect.bottom - 3.0)
        }
        Shape::Joystick => (0.0, 0.0),
    };
    let fingers = [
        finger(0, Job::Character, 70.0, 32.0),
        finger(1, Job::Button(2), button.0, button.1),
        finger(2, Job::Ignored, 95.0, 50.0),
    ];
    let (width, height) = (layout.width() as usize, layout.height() as usize);
    let views = [
        (Mode::Normal, Deflection::NEUTRAL, &[][..]),
        (Mode::Joystick, Deflection::new(0.6, 0.7), &fingers[..]),
    ];
    let images = views.map(|(mode, knob, fingers)| {
        let mut pixels = vec![0; width * height];
        let mut canvas = Canvas {
            width,
            height,
            pixels: &mut pixels,
        };
        let mut touches = Touches {
            fingers,
            ..Touches::default()
        };
        if !fingers.is_empty() {
            touches.buttons[2] = Light::Pressed;
            touches.buttons[4] = Light::Aimed;
        }
        paint(&mut canvas, layout, mode, knob, &touches);
        pixels
    });
    for y in 0..height {
        for image in &images {
            for x in 0..width {
                // A game-like background shows through the transparent parts.
                let background = if (x / 16 + y / 16) % 2 == 0 {
                    [70, 120, 70]
                } else {
                    [90, 140, 90]
                };
                let pixel = image[y * width + x];
                let alpha = pixel >> 24;
                let channel = |shift: u32, under: u32| {
                    (((pixel >> shift) & 0xFF) + under * (255 - alpha) / 255) as u8
                };
                out.write_all(&[
                    channel(16, background[0]),
                    channel(8, background[1]),
                    channel(0, background[2]),
                ])?;
            }
        }
    }
    Ok(())
}
