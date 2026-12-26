//! Draws the window into a pixel buffer: every pixel works out how far it is
//! from each shape, which gives smooth edges without a graphics library.

mod pad;

use super::layout::{Button, Layout, Shape, length, rounded_box};
use super::model::Mode;
use crate::fingers::{Finger, MAX_BUTTONS};
use crate::stick::Deflection;

/// Pixels as `0xAARRGGBB`, color already multiplied by alpha, top row first.
pub struct Canvas<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a mut [u32],
}

/// How a button of the pad is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Light {
    #[default]
    Off,
    /// Under a finger, but not pressed yet.
    Aimed,
    Pressed,
}

/// What is going on on the pad.
#[derive(Debug, Clone, Copy, Default)]
pub struct Touches<'a> {
    pub fingers: &'a [Finger],
    pub buttons: [Light; MAX_BUTTONS],
}

type Rgb = [f32; 3];

const BAR: Rgb = [0.11, 0.11, 0.13];
const BAR_ALPHA: f32 = 0.94;
/// How much of the title bar remains visible in joystick mode.
const BAR_FADE: f32 = 0.35;
const ICON: Rgb = [0.93, 0.93, 0.95];
const ICON_ALPHA: f32 = 0.92;

const RING: Rgb = [0.26, 0.26, 0.29];
const RING_ACTIVE: Rgb = [0.16, 0.55, 1.0];
const GROOVE: Rgb = [0.04, 0.04, 0.05];
const WELL: Rgb = [0.085, 0.085, 0.1];
const KNOB_RIM: Rgb = [0.3, 0.3, 0.33];

/// Radii as fractions of the base radius.
const RING_INNER: f32 = 0.9;
const WELL_RADIUS: f32 = 0.86;
/// The icon's ring is thicker, so it still shows at 16 pixels.
const ICON_RING_INNER: f32 = 0.76;
const ICON_WELL_RADIUS: f32 = 0.7;
/// The icon's knob is pushed up a little: throttle.
const ICON_KNOB: (f32, f32) = (0.0, 0.35);
const KNOB_RADIUS: f32 = 0.4;
/// The knob's flat rim, as a fraction of the knob radius.
const KNOB_FACE: f32 = 0.86;

/// The program's icon: the joystick alone, ring lit, filling a square canvas.
pub fn paint_icon(canvas: &mut Canvas<'_>) {
    let scene = Scene::icon(canvas.width.min(canvas.height) as f32);
    fill(canvas, |_, at| scene.joystick(at));
}

/// Gives every pixel the color for its row and its center point.
fn fill(canvas: &mut Canvas<'_>, color: impl Fn(usize, (f32, f32)) -> Pixel) {
    let rows = canvas
        .pixels
        .chunks_exact_mut(canvas.width.max(1))
        .take(canvas.height);
    for (y, row) in rows.enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            *pixel = color(y, (x as f32 + 0.5, y as f32 + 0.5)).pack();
        }
    }
}

/// Draws every pixel from scratch. The reference for [`Painter`]. The
/// joystick shows the knob; the pad also shows what the fingers touch.
pub fn paint(
    canvas: &mut Canvas<'_>,
    layout: &Layout,
    mode: Mode,
    knob: Deflection,
    touches: &Touches<'_>,
) {
    if let Shape::Pad(shape) = layout.shape() {
        return pad::paint(canvas, layout, shape, mode, knob, touches);
    }
    let bar = TitleBar::new(layout, mode);
    let scene = Scene::new(layout, mode, knob);
    let bar_height = layout.title_bar_height() as usize;
    fill(canvas, |y, at| {
        if y < bar_height {
            bar.pixel(at)
        } else {
            scene.joystick(at)
        }
    });
}

/// Draws the same pixels as [`paint`], fast enough to follow the touchpad:
/// everything but the knob is drawn once per mode and kept, and each frame
/// only the square around the knob and its shadow is drawn again.
pub struct Painter {
    layout: Layout,
    background: Option<Background>,
    pad: pad::Painter,
}

impl Painter {
    pub fn new(layout: Layout) -> Self {
        Self {
            layout,
            background: None,
            pad: pad::Painter::new(),
        }
    }

    pub fn paint(
        &mut self,
        canvas: &mut Canvas<'_>,
        mode: Mode,
        knob: Deflection,
        touches: &Touches<'_>,
    ) {
        if let Shape::Pad(shape) = self.layout.shape() {
            return self
                .pad
                .paint(canvas, &self.layout, shape, mode, knob, touches);
        }
        let scene = Scene::new(&self.layout, mode, knob);
        let (width, height) = (canvas.width, canvas.height);
        let background = match self.background.take() {
            Some(kept) if kept.fits(mode, width, height) => kept,
            _ => Background::new(
                &scene,
                &TitleBar::new(&self.layout, mode),
                mode,
                width,
                height,
            ),
        };
        let shared = canvas.pixels.len().min(background.packed.len());
        canvas.pixels[..shared].copy_from_slice(&background.packed[..shared]);

        let (x_range, y_range) = scene.knob_square(width, height);
        for y in y_range {
            for x in x_range.clone() {
                let i = y * width + x;
                let Some(target) = canvas.pixels.get_mut(i) else {
                    continue;
                };
                let mut pixel = background.pixels[i];
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                scene.knob_layers(&mut pixel, at, background.under[i]);
                *target = pixel.pack();
            }
        }
        self.background = Some(background);
    }
}

/// The window without the knob, for one mode and size.
struct Background {
    mode: Mode,
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
    under: Vec<Under>,
    packed: Vec<u32>,
}

impl Background {
    fn new(scene: &Scene, bar: &TitleBar, mode: Mode, width: usize, height: usize) -> Self {
        let bar_height = scene.bar_height as usize;
        let mut pixels = Vec::with_capacity(width * height);
        let mut under = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let at = (x as f32 + 0.5, y as f32 + 0.5);
                let (pixel, below) = if y < bar_height {
                    (bar.pixel(at), Under::default())
                } else {
                    scene.base(at)
                };
                pixels.push(pixel);
                under.push(below);
            }
        }
        let packed = pixels.iter().map(Pixel::pack).collect();
        Self {
            mode,
            width,
            height,
            pixels,
            under,
            packed,
        }
    }

    fn fits(&self, mode: Mode, width: usize, height: usize) -> bool {
        (self.mode, self.width, self.height) == (mode, width, height)
    }
}

/// What the knob's layers need to know about the base beneath a pixel.
#[derive(Debug, Clone, Copy, Default)]
struct Under {
    base: f32,
    in_groove: f32,
}

/// A pixel being built up, color multiplied by alpha.
#[derive(Debug, Clone, Copy, Default)]
struct Pixel {
    rgb: Rgb,
    alpha: f32,
}

impl Pixel {
    fn cover(&mut self, color: Rgb, alpha: f32) {
        let alpha = alpha.clamp(0.0, 1.0);
        for (mine, theirs) in self.rgb.iter_mut().zip(color) {
            *mine = theirs.clamp(0.0, 1.0) * alpha + *mine * (1.0 - alpha);
        }
        self.alpha = alpha + self.alpha * (1.0 - alpha);
    }

    fn pack(&self) -> u32 {
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
        let alpha = byte(self.alpha);
        let [r, g, b] = self.rgb.map(|channel| byte(channel).min(alpha));
        alpha << 24 | r << 16 | g << 8 | b
    }
}

/// How much of a pixel a shape covers, from the pixel's distance to the
/// shape's edge (negative inside).
fn coverage(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * amount)
}

fn shade(color: Rgb, factor: f32) -> Rgb {
    color.map(|channel| channel * factor)
}

struct TitleBar {
    scale: f32,
    width: f32,
    height: f32,
    fade: f32,
    buttons: [(Button, f32, f32); Button::ALL.len()],
    button_size: f32,
}

impl TitleBar {
    fn new(layout: &Layout, mode: Mode) -> Self {
        let buttons = Button::ALL.map(|button| {
            let rect = layout.button_rect(button);
            (
                button,
                (rect.left + rect.right) as f32 / 2.0,
                (rect.top + rect.bottom) as f32 / 2.0,
            )
        });
        let close = layout.button_rect(Button::Close);
        Self {
            scale: layout.scale(),
            width: layout.width() as f32,
            height: layout.title_bar_height() as f32,
            fade: if mode == Mode::Joystick {
                BAR_FADE
            } else {
                1.0
            },
            buttons,
            button_size: (close.right - close.left) as f32,
        }
    }

    fn pixel(&self, (x, y): (f32, f32)) -> Pixel {
        let mut pixel = Pixel::default();
        let corner = 8.0 * self.scale;
        let half = (self.width / 2.0, self.height / 2.0);
        let bar = coverage(rounded_box(x - half.0, y - half.1, half.0, half.1, corner));
        pixel.cover(BAR, BAR_ALPHA * bar * self.fade);

        let unit = self.button_size / 32.0;
        for &(button, center_x, center_y) in &self.buttons {
            if (x - center_x).abs() > self.button_size / 2.0 {
                continue;
            }
            let icon = icon_distance(button, (x - center_x) / unit, (y - center_y) / unit);
            pixel.cover(ICON, ICON_ALPHA * coverage(icon * unit) * bar * self.fade);
        }
        pixel
    }
}

/// The resize handle: three short diagonal lines in the corner.
struct Grip {
    left: f32,
    top: f32,
    size: f32,
    scale: f32,
}

impl Grip {
    /// Shown in normal mode only.
    fn new(layout: &Layout, mode: Mode) -> Option<Self> {
        let rect = layout.grip_rect();
        (mode == Mode::Normal).then(|| Self {
            left: rect.left as f32,
            top: rect.top as f32,
            size: (rect.right - rect.left) as f32,
            scale: layout.scale(),
        })
    }

    fn cover(&self, pixel: &mut Pixel, (x, y): (f32, f32), alpha: f32) {
        if x < self.left || y < self.top {
            return;
        }
        // Lines across the corner, where x + y is constant.
        let along = (x - self.left) + (y - self.top);
        let line = [1.0, 1.35, 1.7]
            .map(|at| {
                ((along - at * self.size).abs() / std::f32::consts::SQRT_2) - 0.7 * self.scale
            })
            .into_iter()
            .fold(f32::INFINITY, f32::min);
        pixel.cover(ICON, 0.6 * coverage(line) * alpha);
    }
}

struct Scene {
    scale: f32,
    bar_height: f32,
    center: (f32, f32),
    radius: f32,
    ring: Rgb,
    /// Where the ring and the well begin, as fractions of `radius`.
    ring_inner: f32,
    well: f32,
    knob: (f32, f32),
    grip: Option<Grip>,
}

impl Scene {
    fn new(layout: &Layout, mode: Mode, knob: Deflection) -> Self {
        let center = layout.joystick_center();
        let radius = layout.base_radius();
        let travel = (WELL_RADIUS - KNOB_RADIUS) * radius;
        Self {
            scale: layout.scale(),
            bar_height: layout.title_bar_height() as f32,
            center,
            radius,
            ring: if mode == Mode::Joystick {
                RING_ACTIVE
            } else {
                RING
            },
            ring_inner: RING_INNER,
            well: WELL_RADIUS,
            // Up on the stick is up on the screen, where y gets smaller.
            knob: (center.0 + knob.x() * travel, center.1 - knob.y() * travel),
            grip: Grip::new(layout, mode),
        }
    }

    fn icon(size: f32) -> Self {
        let center = (size / 2.0, size / 2.0);
        let radius = size / 2.0 - size / 64.0;
        let travel = (ICON_WELL_RADIUS - KNOB_RADIUS) * radius;
        Self {
            scale: size / 240.0,
            bar_height: 0.0,
            center,
            radius,
            ring: RING_ACTIVE,
            ring_inner: ICON_RING_INNER,
            well: ICON_WELL_RADIUS,
            knob: (
                center.0 + ICON_KNOB.0 * travel,
                center.1 - ICON_KNOB.1 * travel,
            ),
            grip: None,
        }
    }

    fn joystick(&self, at: (f32, f32)) -> Pixel {
        let (mut pixel, under) = self.base(at);
        self.knob_layers(&mut pixel, at, under);
        pixel
    }

    /// The pixels the knob and its shadow can reach, clipped to the canvas.
    fn knob_square(
        &self,
        width: usize,
        height: usize,
    ) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        // The shadow reaches 1.3 knob radii from a point 0.12 radii below
        // the knob; one more pixel covers the edge pixels.
        let reach = 1.42 * KNOB_RADIUS * self.radius + 1.0;
        let span = |center: f32, low: usize, high: usize| {
            let from = ((center - reach).floor().max(0.0) as usize).max(low);
            let to = ((center + reach).ceil().max(0.0) as usize).min(high);
            from..to.max(from)
        };
        (
            span(self.knob.0, 0, width),
            span(self.knob.1, self.bar_height as usize, height),
        )
    }

    /// The joystick without the knob: well, groove and ring.
    fn base(&self, (x, y): (f32, f32)) -> (Pixel, Under) {
        let mut pixel = Pixel::default();
        let (dx, dy) = (x - self.center.0, y - self.center.1);
        let distance = length(dx, dy);
        let base = coverage(distance - self.radius);
        if base == 0.0 {
            if let Some(grip) = &self.grip {
                grip.cover(&mut pixel, (x, y), 1.0);
            }
            return (pixel, Under::default());
        }

        // Base, from the center outwards: well, groove, ring. Light comes
        // from the top, so the ring is brighter where it faces up.
        let well = shade(WELL, 1.0 - 0.35 * (distance / self.radius).powi(2));
        let lit_ring = shade(self.ring, 1.0 - 0.25 * dy / distance.max(1.0));
        let in_groove = 1.0 - coverage(distance - self.well * self.radius);
        let in_ring = 1.0 - coverage(distance - self.ring_inner * self.radius);
        pixel.cover(mix(mix(well, GROOVE, in_groove), lit_ring, in_ring), base);
        (pixel, Under { base, in_groove })
    }

    /// The knob and the shadow it casts, over the base.
    fn knob_layers(&self, pixel: &mut Pixel, (x, y): (f32, f32), under: Under) {
        let Under { base, in_groove } = under;
        if base == 0.0 {
            return;
        }
        let knob_radius = KNOB_RADIUS * self.radius;
        let (kx, ky) = (x - self.knob.0, y - self.knob.1);
        let from_knob = length(kx, ky);

        // Soft shadow the knob casts on the well, a little below it.
        let shadow_reach = 0.3 * knob_radius;
        let from_shadow = length(kx, ky - 0.12 * knob_radius) - knob_radius;
        let shadow = (1.0 - from_shadow / shadow_reach).clamp(0.0, 1.0);
        pixel.cover([0.0; 3], 0.55 * shadow * shadow * (1.0 - in_groove) * base);

        let knob = coverage(from_knob - knob_radius) * base;
        if knob == 0.0 {
            return;
        }

        // Knob: a raised rim around a concave, finely ridged face. Being
        // concave, the face is brighter towards its lower edge.
        let along = from_knob / knob_radius;
        let ridges = 0.012 * (from_knob / self.scale * 1.6).sin();
        let face_light = (0.15 + 0.1 * along * along + ridges) * (1.0 + 0.18 * ky / knob_radius);
        let face = [face_light, face_light, face_light * 1.07];
        let rim = shade(KNOB_RIM, 1.0 - 0.35 * ky / from_knob.max(1.0));
        let on_rim = 1.0 - coverage(from_knob - KNOB_FACE * knob_radius);
        pixel.cover(mix(face, rim, on_rim), knob);
    }
}

/// Distance to a line segment with round ends.
fn stroke((x, y): (f32, f32), from: (f32, f32), to: (f32, f32), half_width: f32) -> f32 {
    let (px, py) = (x - from.0, y - from.1);
    let (sx, sy) = (to.0 - from.0, to.1 - from.1);
    let along = ((px * sx + py * sy) / (sx * sx + sy * sy)).clamp(0.0, 1.0);
    length(px - sx * along, py - sy * along) - half_width
}

/// Distance to a button's icon, in a 32-unit square centered on the origin.
fn icon_distance(button: Button, x: f32, y: f32) -> f32 {
    let at = (x, y);
    match button {
        // Three lines, as on the controller.
        Button::Menu => [-4.0, 0.0, 4.0]
            .map(|line| stroke(at, (-5.0, line), (5.0, line), 0.75))
            .into_iter()
            .fold(f32::INFINITY, f32::min),
        // Two windows, one in front of the other, as on the controller.
        Button::View => {
            let front = rounded_box(x - 1.75, y - 1.75, 4.0, 3.25, 1.0);
            let back = rounded_box(x + 1.75, y + 1.75, 4.0, 3.25, 1.0);
            let hidden = 1.5 - front;
            (front.abs() - 0.6).min((back.abs() - 0.6).max(hidden))
        }
        Button::Close => stroke(at, (-4.5, -4.5), (4.5, 4.5), 0.75).min(stroke(
            at,
            (-4.5, 4.5),
            (4.5, -4.5),
            0.75,
        )),
        Button::Minimize => stroke(at, (-5.0, 0.0), (5.0, 0.0), 0.75),
        // A circle, half filled.
        Button::Opacity => {
            let from_edge = length(x, y) - 5.5;
            (from_edge.abs() - 0.75).min(from_edge.max(-x))
        }
        // Two sliders.
        Button::Settings => stroke(at, (-5.5, -3.0), (5.5, -3.0), 0.6)
            .min(stroke(at, (-5.5, 3.0), (5.5, 3.0), 0.6))
            .min(length(x + 2.0, y + 3.0) - 2.2)
            .min(length(x - 2.0, y - 3.0) - 2.2),
    }
}
