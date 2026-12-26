//! Where everything sits in the window: a slim title bar above a round
//! joystick or a picture of the touchpad. All results are in physical pixels.

use crate::fingers::{MAX_BUTTONS, Places};
use crate::gamepad::{MenuButton, PadButton};
use crate::touchpad::PadSize;

/// Sizes at 100% display scaling.
const TITLE_BAR_HEIGHT: f32 = 32.0;
const BUTTON_SIZE: f32 = 32.0;
/// Leaves room to drag the window between the title bar buttons.
pub const MIN_JOYSTICK_SIDE: f32 = 232.0;
pub const DEFAULT_JOYSTICK_SIDE: f32 = 240.0;
pub const MIN_PAD_WIDTH: f32 = 240.0;
pub const DEFAULT_PAD_WIDTH: f32 = 360.0;
pub(super) const PAD_CORNER: f32 = 12.0;
/// Gap between the joystick's base and the edge of the window.
const BASE_MARGIN: f32 = 2.0;
/// The resize handle: a square in the bottom-right corner.
const GRIP_SIZE: f32 = 20.0;
/// Each notch of scrolling changes the size by this factor.
const SCROLL_GROWTH: f32 = 1.1;

/// Title bar buttons, left to right: the controller's at the far left, the
/// window's at the far right, and room to drag the window between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Menu,
    View,
    Opacity,
    Settings,
    Minimize,
    Close,
}

impl Button {
    pub const ALL: [Button; 6] = [
        Button::Menu,
        Button::View,
        Button::Opacity,
        Button::Settings,
        Button::Minimize,
        Button::Close,
    ];

    /// The controller button it presses, if it is one.
    pub fn menu_button(self) -> Option<MenuButton> {
        match self {
            Self::Menu => Some(MenuButton::Menu),
            Self::View => Some(MenuButton::View),
            Self::Opacity | Self::Settings | Self::Minimize | Self::Close => None,
        }
    }
}

/// What lies under a point of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Region {
    DragArea,
    Button(Button),
    /// The joystick, or the whole pad.
    Joystick,
    ResizeHandle,
    /// Transparent: around the joystick or the pad, or off the window.
    Outside,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// The touchpad, as the window shows it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pad {
    pub size: PadSize,
    pub places: Places,
    pub labels: [PadButton; MAX_BUTTONS],
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "there is one, and it is copied rarely"
)]
pub enum Shape {
    /// A round joystick in a square.
    Joystick,
    /// A rectangle with the touchpad's proportions.
    Pad(Pad),
}

impl Shape {
    fn min_size(&self) -> f32 {
        match self {
            Self::Joystick => MIN_JOYSTICK_SIDE,
            Self::Pad(_) => MIN_PAD_WIDTH,
        }
    }

    /// Height of the area below the title bar, as a share of its width.
    fn height_ratio(&self) -> f32 {
        match self {
            Self::Joystick => 1.0,
            Self::Pad(pad) => {
                let ratio = pad.size.height_mm / pad.size.width_mm;
                if ratio.is_nan() {
                    0.6
                } else {
                    ratio.clamp(0.4, 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    shape: Shape,
    /// The window's width at 100% scaling.
    size: f32,
    width: i32,
    /// Height of the area below the title bar.
    area: i32,
    bar: i32,
    button: i32,
    scale: f32,
}

impl Layout {
    /// The round joystick. `side` is the side of its area at 100% scaling;
    /// `scale` is the display scaling (1.5 for 150%).
    pub fn new(side: f32, scale: f32) -> Self {
        Self::shaped(Shape::Joystick, side, scale)
    }

    /// The touchpad, `width` wide at 100% scaling.
    pub fn pad(pad: Pad, width: f32, scale: f32) -> Self {
        Self::shaped(Shape::Pad(pad), width, scale)
    }

    fn shaped(shape: Shape, size: f32, scale: f32) -> Self {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        // `max` also replaces a NaN size with the minimum.
        let size = size.max(shape.min_size());
        let pixels = |size: f32| (size * scale).round() as i32;
        Self {
            shape,
            size,
            width: pixels(size),
            area: pixels(size * shape.height_ratio()),
            bar: pixels(TITLE_BAR_HEIGHT),
            button: pixels(BUTTON_SIZE),
            scale,
        }
    }

    /// The same window with another size, at 100% scaling.
    pub fn resized(&self, size: f32) -> Self {
        Self::shaped(self.shape, size, self.scale)
    }

    /// The same window at another display scaling.
    pub fn rescaled(&self, scale: f32) -> Self {
        Self::shaped(self.shape, self.size, scale)
    }

    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// The width the layout was made for, at 100% scaling.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// The size at 100% scaling that puts the window's bottom-right corner
    /// nearest `(x, y)`, in window pixels; it follows the farther direction.
    pub fn size_for_corner(&self, x: i32, y: i32) -> f32 {
        let from_height = (y - self.bar) as f32 / self.shape.height_ratio();
        ((x as f32).max(from_height) / self.scale).max(self.shape.min_size())
    }

    /// The size at 100% scaling after scrolling `notches` (up is positive).
    pub fn size_after_scroll(&self, notches: f32) -> f32 {
        (self.size * SCROLL_GROWTH.powf(notches)).max(self.shape.min_size())
    }

    /// The largest size at 100% scaling whose window fits in `width` by
    /// `height` pixels.
    pub fn largest_size(&self, width: i32, height: i32) -> f32 {
        let from_height = (height - self.bar) as f32 / self.shape.height_ratio();
        (width as f32).min(from_height) / self.scale
    }

    pub fn grip_rect(&self) -> Rect {
        let size = (GRIP_SIZE * self.scale).round() as i32;
        Rect {
            left: self.width() - size,
            top: self.height() - size,
            right: self.width(),
            bottom: self.height(),
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.bar + self.area
    }

    pub fn title_bar_height(&self) -> i32 {
        self.bar
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn button_rect(&self, button: Button) -> Rect {
        let index = button as usize;
        let left = if button.menu_button().is_some() {
            index as i32 * self.button
        } else {
            self.width - (Button::ALL.len() - index) as i32 * self.button
        };
        Rect {
            left,
            top: 0,
            right: left + self.button,
            bottom: self.bar,
        }
    }

    /// Center of the joystick or the pad, in window pixels.
    pub fn joystick_center(&self) -> (f32, f32) {
        (
            self.width as f32 / 2.0,
            self.bar as f32 + self.area as f32 / 2.0,
        )
    }

    /// Half the width and half the height of the pad.
    pub(super) fn pad_half_size(&self) -> (f32, f32) {
        let margin = BASE_MARGIN * self.scale;
        (
            self.width as f32 / 2.0 - margin,
            self.area as f32 / 2.0 - margin,
        )
    }

    /// Radius of the joystick's round base.
    pub fn base_radius(&self) -> f32 {
        self.width as f32 / 2.0 - BASE_MARGIN * self.scale
    }

    pub fn region_at(&self, x: i32, y: i32) -> Region {
        if !(0..self.width()).contains(&x) || !(0..self.height()).contains(&y) {
            return Region::Outside;
        }
        if y < self.bar {
            return Button::ALL
                .into_iter()
                .find(|&button| {
                    let rect = self.button_rect(button);
                    (rect.left..rect.right).contains(&x)
                })
                .map_or(Region::DragArea, Region::Button);
        }
        let grip = self.grip_rect();
        if x >= grip.left && y >= grip.top {
            return Region::ResizeHandle;
        }
        let (center_x, center_y) = self.joystick_center();
        let (dx, dy) = (x as f32 + 0.5 - center_x, y as f32 + 0.5 - center_y);
        let from_edge = match self.shape {
            Shape::Joystick => dx.hypot(dy) - self.base_radius(),
            Shape::Pad(_) => {
                let (half_width, half_height) = self.pad_half_size();
                rounded_box(dx, dy, half_width, half_height, PAD_CORNER * self.scale)
            }
        };
        if from_edge <= 0.0 {
            Region::Joystick
        } else {
            Region::Outside
        }
    }

    /// Where the cursor is kept in joystick mode, so every click lands on the
    /// joystick and never on the game: the largest square inside the base, or
    /// the pad short of its corners and the resize handle.
    pub fn cursor_cage(&self) -> Rect {
        let (center_x, center_y) = self.joystick_center();
        let (half_width, half_height) = match self.shape {
            Shape::Joystick => {
                let half = (self.base_radius() * std::f32::consts::FRAC_1_SQRT_2).floor() - 1.0;
                (half, half)
            }
            Shape::Pad(_) => {
                let edge = (GRIP_SIZE * self.scale).round() + 1.0;
                (
                    self.width as f32 / 2.0 - edge,
                    self.area as f32 / 2.0 - edge,
                )
            }
        };
        Rect {
            left: (center_x - half_width).ceil() as i32,
            top: (center_y - half_height).ceil() as i32,
            right: (center_x + half_width).floor() as i32,
            bottom: (center_y + half_height).floor() as i32,
        }
    }
}

/// Distance to a box with rounded corners, centered on the origin.
pub(super) fn rounded_box(x: f32, y: f32, half_width: f32, half_height: f32, corner: f32) -> f32 {
    let qx = x.abs() - (half_width - corner);
    let qy = y.abs() - (half_height - corner);
    length(qx.max(0.0), qy.max(0.0)) + qx.max(qy).min(0.0) - corner
}

/// `f32::hypot` also guards against huge numbers, which takes much longer and
/// never happens here.
pub(super) fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}
