//! Times drawing the joystick while it is driven, to keep it light:
//! `cargo run --release -p padpilot-core --example paint_speed -- [frames.bin] [pad]`
//! With a file name, also saves the pixels, to compare two versions.

use std::time::Instant;

use padpilot_core::action_rpg::PadSettings;
use padpilot_core::fingers::{Finger, Job, Phase};
use padpilot_core::overlay::layout::Layout;
use padpilot_core::overlay::model::Mode;
use padpilot_core::overlay::paint::{Canvas, Light, Painter, Touches};
use padpilot_core::stick::{Deflection, Point};
use padpilot_core::touchpad::PadSize;

const FRAMES: usize = 2000;

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let layout = if args.iter().any(|arg| arg == "pad") {
        Layout::pad(PadSettings::default().pad(PadSize::TYPICAL), 360.0, 1.25)
    } else {
        Layout::new(232.0, 1.25)
    };
    let (width, height) = (layout.width() as usize, layout.height() as usize);
    let mut painter = Painter::new(layout);
    let mut pixels = vec![0u32; width * height];
    let mut saved = Vec::new();
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        let (x, y) = (frame as f32 * 0.05).sin_cos();
        // One finger runs the character and another holds a button.
        let finger = |id, job, x, y| Finger {
            id,
            job,
            phase: Phase::Down,
            at: Point { x, y },
        };
        let fingers = [
            finger(0, Job::Character, 70.0 + x * 20.0, 37.0 + y * 20.0),
            finger(1, Job::Button(frame / 100 % 6), 8.0, 37.0),
        ];
        let mut touches = Touches {
            fingers: &fingers,
            ..Touches::default()
        };
        touches.buttons[frame / 100 % 6] = Light::Pressed;
        let started = Instant::now();
        let mut canvas = Canvas {
            width,
            height,
            pixels: &mut pixels,
        };
        painter.paint(
            &mut canvas,
            Mode::Joystick,
            Deflection::new(x * 0.8, y * 0.8),
            &touches,
        );
        times.push(started.elapsed());
        if frame % 100 == 0 {
            saved.extend(pixels.iter().flat_map(|pixel| pixel.to_le_bytes()));
        }
    }
    times.sort();
    println!(
        "{width}x{height}: median {:?}, 95% under {:?}",
        times[FRAMES / 2],
        times[FRAMES * 95 / 100]
    );
    match args.into_iter().find(|arg| arg != "pad") {
        Some(path) => std::fs::write(path, saved),
        None => Ok(()),
    }
}
