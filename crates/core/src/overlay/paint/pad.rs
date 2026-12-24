//! Draws the window in the shape of the touchpad: the line of buttons, the
//! one being pressed, and a dot for each finger.

use std::ops::Range;

use super::{Canvas, Grip, ICON, ICON_ALPHA, Light, Pixel, RING, RING_ACTIVE, Rgb, Touches, WELL};
use super::{TitleBar, coverage, fill, length, mix, shade, stroke};
use crate::fingers::{Finger, Job, MAX_BUTTONS, Phase, Side};
use crate::gamepad::PadButton;
use crate::overlay::layout::{Layout, PAD_CORNER, Pad, rounded_box};
use crate::overlay::model::Mode;
use crate::stick::Deflection;

const BORDER: f32 = 4.0;
/// Between a button and its neighbors, and between it and the border.
const BUTTON_GAP: f32 = 1.5;
const BUTTON_CORNER: f32 = 5.0;
const BUTTON: Rgb = [0.19, 0.19, 0.215];
/// As a share of half the smaller side of the character area.
const GAUGE_RADIUS: f32 = 0.55;
const GAUGE_KNOB: f32 = 7.0;
const DOT_RADIUS: f32 = 8.0;
const DOT: Rgb = [0.93, 0.93, 0.95];
const DOT_IGNORED: Rgb = [0.4, 0.4, 0.43];

pub(super) fn paint(
    canvas: &mut Canvas<'_>,
    layout: &Layout,
    pad: &Pad,
    mode: Mode,
    knob: Deflection,
    touches: &Touches<'_>,
) {
    let bar = TitleBar::new(layout, mode);
    let scene = Scene::new(layout, pad, mode, knob);
    let bar_height = layout.title_bar_height() as usize;
    fill(canvas, |y, at| {
        if y < bar_height {
            bar.pixel(at)
        } else {
            scene.pixel(at, touches)
        }
    });
}

/// Keeps the pad without fingers, and draws again only what they change.
pub(super) struct Painter {
    background: Option<Background>,
}

struct Background {
    mode: Mode,
    size: (usize, usize),
    packed: Vec<u32>,
}

impl Painter {
    pub fn new() -> Self {
        Self { background: None }
    }

    pub fn paint(
        &mut self,
        canvas: &mut Canvas<'_>,
        layout: &Layout,
        pad: &Pad,
        mode: Mode,
        knob: Deflection,
        touches: &Touches<'_>,
    ) {
        let size = (canvas.width, canvas.height);
        let background = match self.background.take() {
            Some(kept) if (kept.mode, kept.size) == (mode, size) => kept,
            _ => {
                let mut packed = vec![0; size.0 * size.1];
                let mut blank = Canvas {
                    width: size.0,
                    height: size.1,
                    pixels: &mut packed,
                };
                let nothing = (Deflection::NEUTRAL, Touches::default());
                paint(&mut blank, layout, pad, mode, nothing.0, &nothing.1);
                Background { mode, size, packed }
            }
        };
        let shared = canvas.pixels.len().min(background.packed.len());
        canvas.pixels[..shared].copy_from_slice(&background.packed[..shared]);
        self.background = Some(background);

        let scene = Scene::new(layout, pad, mode, knob);
        if knob != Deflection::NEUTRAL {
            let (center, half) = scene.gauge.moving_part(scene.scale);
            scene.redraw(canvas, center, half, touches);
        }
        for (button, light) in scene.lit(touches) {
            if light != Light::Off {
                scene.redraw(canvas, button.center, button.half, touches);
            }
        }
        for finger in on_the_pad(touches.fingers) {
            let reach = DOT_RADIUS * scene.scale;
            scene.redraw(canvas, scene.dot(finger), (reach, reach), touches);
        }
    }
}

fn on_the_pad(fingers: &[Finger]) -> impl Iterator<Item = &Finger> {
    fingers
        .iter()
        .filter(|finger| finger.phase != Phase::Lifted)
}

#[derive(Clone, Copy)]
struct DrawnButton {
    center: (f32, f32),
    half: (f32, f32),
    label: PadButton,
}

struct Scene {
    scale: f32,
    top: usize,
    center: (f32, f32),
    half: (f32, f32),
    border: Rgb,
    buttons: [DrawnButton; MAX_BUTTONS],
    count: usize,
    /// Pixels per millimeter of the touchpad.
    per_mm: (f32, f32),
    grip: Option<Grip>,
    gauge: Gauge,
}

/// Where the character is running and how hard, in the middle of the area
/// that controls it.
struct Gauge {
    center: (f32, f32),
    radius: f32,
    knob: (f32, f32),
    is_running: bool,
}

impl Gauge {
    fn new(area: (f32, f32), half: (f32, f32), knob: Deflection) -> Self {
        let radius = GAUGE_RADIUS * half.0.min(half.1);
        Self {
            center: area,
            radius,
            knob: (area.0 + knob.x() * radius, area.1 - knob.y() * radius),
            is_running: knob != Deflection::NEUTRAL,
        }
    }

    /// The box around the line and the knob, as its center and half its size.
    fn moving_part(&self, scale: f32) -> ((f32, f32), (f32, f32)) {
        let span = |from: f32, to: f32| {
            let half = (to - from).abs() / 2.0 + GAUGE_KNOB * scale;
            ((from + to) / 2.0, half)
        };
        let (x, half_width) = span(self.center.0, self.knob.0);
        let (y, half_height) = span(self.center.1, self.knob.1);
        ((x, y), (half_width, half_height))
    }

    fn cover(&self, pixel: &mut Pixel, at: (f32, f32), scale: f32) {
        let from_center = length(at.0 - self.center.0, at.1 - self.center.1);
        if from_center > self.radius + (GAUGE_KNOB + 1.0) * scale {
            return;
        }
        let from_ring = (from_center - self.radius).abs() - scale;
        pixel.cover(RING, coverage(from_ring));
        if !self.is_running {
            pixel.cover(RING, coverage(from_center - 3.0 * scale));
            return;
        }
        let from_line = stroke(at, self.center, self.knob, 2.0 * scale);
        let from_knob = length(at.0 - self.knob.0, at.1 - self.knob.1) - GAUGE_KNOB * scale;
        pixel.cover(RING_ACTIVE, coverage(from_line.min(from_knob)));
    }
}

impl Scene {
    fn new(layout: &Layout, pad: &Pad, mode: Mode, knob: Deflection) -> Self {
        let scale = layout.scale();
        let (center, half) = (layout.joystick_center(), layout.pad_half_size());
        let per_mm = (
            2.0 * half.0 / pad.size.width_mm.max(1.0),
            2.0 * half.1 / pad.size.height_mm.max(1.0),
        );
        let gap = BUTTON_GAP * scale;
        // One direction of a button, from the pad's center. It stays clear of
        // the border.
        let span = |low: f32, high: f32, per_mm: f32, half: f32| {
            let limit = half - BORDER * scale - gap;
            let low = (low * per_mm - half + gap).max(-limit);
            let high = (high * per_mm - half - gap).min(limit);
            ((low + high) / 2.0, ((high - low) / 2.0).max(0.0))
        };
        let buttons = std::array::from_fn(|button| {
            let rect = pad.line.button_rect(button, pad.size);
            let (x, half_width) = span(rect.left, rect.right, per_mm.0, half.0);
            let (y, half_height) = span(rect.top, rect.bottom, per_mm.1, half.1);
            DrawnButton {
                center: (center.0 + x, center.1 + y),
                half: (half_width, half_height),
                label: pad.labels[button],
            }
        });
        // The character area is the pad without the line.
        let (across, down) = (
            pad.line.width_mm * per_mm.0 / 2.0,
            pad.line.width_mm * per_mm.1 / 2.0,
        );
        let ((x, y), taken) = match pad.line.side {
            Side::Left => ((across, 0.0), (across, 0.0)),
            Side::Right => ((-across, 0.0), (across, 0.0)),
            Side::Top => ((0.0, down), (0.0, down)),
            Side::Bottom => ((0.0, -down), (0.0, down)),
        };
        let gauge = Gauge::new(
            (center.0 + x, center.1 + y),
            (half.0 - taken.0, half.1 - taken.1),
            knob,
        );
        Self {
            scale,
            top: layout.title_bar_height() as usize,
            center,
            half,
            border: if mode == Mode::Joystick {
                RING_ACTIVE
            } else {
                RING
            },
            buttons,
            count: pad.line.buttons.min(MAX_BUTTONS),
            per_mm,
            grip: Grip::new(layout, mode),
            gauge,
        }
    }

    /// Where a finger is drawn, kept on the pad.
    fn dot(&self, finger: &Finger) -> (f32, f32) {
        let x = (finger.at.x * self.per_mm.0).clamp(0.0, 2.0 * self.half.0);
        let y = (finger.at.y * self.per_mm.1).clamp(0.0, 2.0 * self.half.1);
        (
            self.center.0 - self.half.0 + x,
            self.center.1 - self.half.1 + y,
        )
    }

    fn lit(&self, touches: &Touches<'_>) -> impl Iterator<Item = (&DrawnButton, Light)> {
        self.buttons[..self.count].iter().zip(touches.buttons)
    }

    fn pixel(&self, at: (f32, f32), touches: &Touches<'_>) -> Pixel {
        let mut pixel = Pixel::default();
        let (dx, dy) = (at.0 - self.center.0, at.1 - self.center.1);
        let corner = PAD_CORNER * self.scale;
        let from_edge = rounded_box(dx, dy, self.half.0, self.half.1, corner);
        let body = coverage(from_edge);
        if body == 0.0 {
            return pixel;
        }
        // Light comes from the top, as on the joystick.
        let height = dy / self.half.1;
        let in_border = 1.0 - coverage(from_edge + BORDER * self.scale);
        let surface = shade(WELL, 1.0 - 0.2 * height);
        let border = shade(self.border, 1.0 - 0.25 * height);
        pixel.cover(mix(surface, border, in_border), body);

        self.gauge.cover(&mut pixel, at, self.scale);
        for (button, light) in self.lit(touches) {
            self.button(&mut pixel, at, button, light);
        }
        for finger in on_the_pad(touches.fingers) {
            let (x, y) = self.dot(finger);
            let from_dot = length(at.0 - x, at.1 - y) - (DOT_RADIUS - 1.0) * self.scale;
            let color = if finger.job == Job::Ignored {
                DOT_IGNORED
            } else {
                DOT
            };
            // A dark rim keeps the dot visible on a lit button.
            pixel.cover([0.0; 3], 0.6 * coverage(from_dot - self.scale) * body);
            pixel.cover(color, coverage(from_dot) * body);
        }
        if let Some(grip) = &self.grip {
            grip.cover(&mut pixel, at, body);
        }
        pixel
    }

    fn button(&self, pixel: &mut Pixel, at: (f32, f32), button: &DrawnButton, light: Light) {
        let (x, y) = (at.0 - button.center.0, at.1 - button.center.1);
        let (half_width, half_height) = button.half;
        if x.abs() > half_width + 1.0 || y.abs() > half_height + 1.0 {
            return;
        }
        let corner = (BUTTON_CORNER * self.scale)
            .min(half_width)
            .min(half_height);
        let from_edge = rounded_box(x, y, half_width, half_height, corner);
        let inside = coverage(from_edge);
        if inside == 0.0 {
            return;
        }
        let color = if light == Light::Pressed {
            RING_ACTIVE
        } else {
            BUTTON
        };
        pixel.cover(shade(color, 1.0 - 0.12 * y / half_height.max(1.0)), inside);
        if light == Light::Aimed {
            let in_outline = 1.0 - coverage(from_edge + 2.0 * self.scale);
            pixel.cover(RING_ACTIVE, in_outline * inside);
        }

        // The label is drawn in a 24-unit square that fits the button.
        let unit = (half_width.min(half_height) / 12.0).max(0.01);
        let label = label_distance(button.label, (x / unit, y / unit));
        pixel.cover(ICON, ICON_ALPHA * coverage(label * unit) * inside);
    }

    /// Draws a box again, plus a pixel around it for its smooth edge.
    fn redraw(
        &self,
        canvas: &mut Canvas<'_>,
        center: (f32, f32),
        half: (f32, f32),
        touches: &Touches<'_>,
    ) {
        let span = |center: f32, half: f32, low: usize, high: usize| -> Range<usize> {
            let from = ((center - half - 1.0).floor().max(0.0) as usize).max(low);
            let to = ((center + half + 1.0).ceil().max(0.0) as usize).min(high);
            from..to.max(from)
        };
        let columns = span(center.0, half.0, 0, canvas.width);
        for y in span(center.1, half.1, self.top, canvas.height) {
            for x in columns.clone() {
                if let Some(target) = canvas.pixels.get_mut(y * canvas.width + x) {
                    let at = (x as f32 + 0.5, y as f32 + 0.5);
                    *target = self.pixel(at, touches).pack();
                }
            }
        }
    }
}

/// A line from the first point to the second.
type Line = ((f32, f32), (f32, f32));

const LETTER_A: &[Line] = &[
    ((-4.0, 6.0), (0.0, -6.0)),
    ((0.0, -6.0), (4.0, 6.0)),
    ((-2.6, 2.0), (2.6, 2.0)),
];
const LETTER_B: &[Line] = &[
    ((-3.5, -6.0), (-3.5, 6.0)),
    ((-3.5, -6.0), (1.0, -6.0)),
    ((1.0, -6.0), (3.0, -4.5)),
    ((3.0, -4.5), (3.0, -1.7)),
    ((3.0, -1.7), (1.0, -0.2)),
    ((-3.5, -0.2), (1.0, -0.2)),
    ((1.0, -0.2), (3.6, 1.5)),
    ((3.6, 1.5), (3.6, 4.3)),
    ((3.6, 4.3), (1.4, 6.0)),
    ((1.4, 6.0), (-3.5, 6.0)),
];
const LETTER_R: &[Line] = &[
    ((-3.5, -6.0), (-3.5, 6.0)),
    ((-3.5, -6.0), (1.0, -6.0)),
    ((1.0, -6.0), (3.3, -4.4)),
    ((3.3, -4.4), (3.3, -1.4)),
    ((3.3, -1.4), (1.0, 0.2)),
    ((1.0, 0.2), (-3.5, 0.2)),
    ((0.3, 0.2), (3.6, 6.0)),
];
const LETTER_L: &[Line] = &[((-3.0, -6.0), (-3.0, 6.0)), ((-3.0, 6.0), (3.4, 6.0))];
const LETTER_T: &[Line] = &[((-4.0, -6.0), (4.0, -6.0)), ((0.0, -6.0), (0.0, 6.0))];
const ARROW_UP: &[Line] = &[
    ((0.0, -6.0), (0.0, 6.0)),
    ((-4.5, -1.5), (0.0, -6.0)),
    ((4.5, -1.5), (0.0, -6.0)),
];
const LETTER_X: &[Line] = &[((-4.0, -6.0), (4.0, 6.0)), ((-4.0, 6.0), (4.0, -6.0))];
const LETTER_Y: &[Line] = &[
    ((-4.0, -6.0), (0.0, 0.2)),
    ((4.0, -6.0), (0.0, 0.2)),
    ((0.0, 0.2), (0.0, 6.0)),
];
/// The lip and the neck of the flask.
const FLASK: &[Line] = &[
    ((-2.8, -6.6), (2.8, -6.6)),
    ((-1.7, -6.6), (-1.7, -2.2)),
    ((1.7, -6.6), (1.7, -2.2)),
];

fn lines(lines: &[Line], at: (f32, f32)) -> f32 {
    lines
        .iter()
        .map(|&(from, to)| stroke(at, from, to, 0.85))
        .fold(f32::INFINITY, f32::min)
}

/// Distance to a button's label, centered on the origin.
fn label_distance(label: PadButton, (x, y): (f32, f32)) -> f32 {
    let pair = |first, second| lines(first, (x + 5.0, y)).min(lines(second, (x - 5.0, y)));
    match label {
        PadButton::A => lines(LETTER_A, (x, y)),
        PadButton::B => lines(LETTER_B, (x, y)),
        PadButton::X => lines(LETTER_X, (x, y)),
        PadButton::Y => lines(LETTER_Y, (x, y)),
        PadButton::Lb => pair(LETTER_L, LETTER_B),
        PadButton::Rb => pair(LETTER_R, LETTER_B),
        PadButton::Lt => pair(LETTER_L, LETTER_T),
        PadButton::Rt => pair(LETTER_R, LETTER_T),
        PadButton::DpadUp => lines(ARROW_UP, (x, y)),
        PadButton::DpadDown => lines(ARROW_UP, (x, -y)),
        PadButton::DpadRight => lines(ARROW_UP, (y, -x)),
        PadButton::Life => {
            let from_bulb = length(x, y - 2.0) - 4.8;
            // Half full.
            let liquid = (from_bulb + 1.8).max(2.0 - y);
            (from_bulb.abs() - 0.8)
                .min(liquid)
                .min(lines(FLASK, (x, y)))
        }
    }
}
