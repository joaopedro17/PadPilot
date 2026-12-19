//! Times drawing the joystick while it is driven, to keep it light:
//! `cargo run --release -p padpilot-core --example paint_speed -- [frames.bin]`
//! With a file name, also saves the pixels, to compare two versions.

use std::time::Instant;

use padpilot_core::overlay::layout::Layout;
use padpilot_core::overlay::model::Mode;
use padpilot_core::overlay::paint::{Canvas, Painter};
use padpilot_core::stick::Deflection;

const FRAMES: usize = 2000;

fn main() -> std::io::Result<()> {
    let layout = Layout::new(200.0, 1.25);
    let (width, height) = (layout.width() as usize, layout.height() as usize);
    let mut painter = Painter::new(layout);
    let mut pixels = vec![0u32; width * height];
    let mut saved = Vec::new();
    let mut times = Vec::with_capacity(FRAMES);
    for frame in 0..FRAMES {
        let (x, y) = (frame as f32 * 0.05).sin_cos();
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
    match std::env::args().nth(1) {
        Some(path) => std::fs::write(path, saved),
        None => Ok(()),
    }
}
