//! Choices shown as small pictures. Only the selected one and the one the
//! cursor is on move.

use std::f32::consts::TAU;
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2,
};
use padpilot_core::action_rpg::Press;
use padpilot_core::overlay::layout::Pad;
use padpilot_core::stick::LiftBehavior;

const PICTURE_HEIGHT: f32 = 42.0;
const HEIGHT: f32 = 70.0;
const FRAME: Duration = Duration::from_millis(33);
/// One round of a picture's movement, in seconds.
const ROUND: f64 = 2.4;
/// The moment a picture shows while it is still.
const STILL: f32 = 0.3;

pub const ACCENT: Color32 = Color32::from_rgb(41, 140, 255);
const WELL: Color32 = Color32::from_rgb(20, 20, 24);
const EDGE: Color32 = Color32::from_rgb(88, 88, 96);
const BUTTON: Color32 = Color32::from_rgb(92, 92, 102);
const FINGER: Color32 = Color32::from_rgb(238, 238, 243);

pub enum Picture {
    Joystick,
    Pad(Pad),
    /// A pad with a finger running the character and another on a button.
    Playing(Pad),
    Press(Press),
    Lift(LiftBehavior),
}

/// A picture with its name below, one of `columns` that fill the row.
pub fn choice<T: PartialEq>(
    ui: &mut egui::Ui,
    columns: usize,
    current: &mut T,
    choice: T,
    text: &str,
    picture: &Picture,
) {
    let gaps = ui.spacing().item_spacing.x * (columns - 1) as f32;
    let width = (super::CONTROLS_WIDTH - gaps) / columns as f32;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click());
    if response.clicked() {
        *current = choice;
        draw(ui, rect, &response, true, text, picture);
    } else {
        let selected = *current == choice;
        draw(ui, rect, &response, selected, text, picture);
    }
}

fn draw(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    selected: bool,
    text: &str,
    picture: &Picture,
) {
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), selected, text)
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let pointed_at = response.hovered() || response.has_focus();
    let visuals = ui.style().interact_selectable(response, selected);
    let border = if selected {
        Stroke::new(2.0, ACCENT)
    } else if pointed_at {
        Stroke::new(2.0, EDGE)
    } else {
        Stroke::NONE
    };
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        6.0,
        ui.visuals().widgets.inactive.weak_bg_fill,
        border,
        StrokeKind::Inside,
    );
    painter.text(
        Pos2::new(rect.center().x, rect.bottom() - 13.0),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(15.0),
        if selected {
            ui.visuals().strong_text_color()
        } else {
            visuals.text_color()
        },
    );
    let moves = selected || pointed_at;
    let time = if moves {
        if ui.input(|input| input.focused) {
            ui.ctx().request_repaint_after(FRAME);
        }
        ((ui.input(|input| input.time) / ROUND).fract()) as f32
    } else {
        STILL
    };
    let area = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 4.0 + PICTURE_HEIGHT / 2.0),
        Vec2::new(rect.width() - 12.0, PICTURE_HEIGHT - 4.0),
    );
    match picture {
        Picture::Joystick => {
            let (x, y) = (time * TAU).sin_cos();
            joystick(&painter, area.center(), Vec2::new(x, y * 0.6), None);
        }
        Picture::Pad(shown) => {
            pad(&painter, area, shown, None);
        }
        Picture::Playing(shown) => playing(&painter, area, shown, time),
        Picture::Press(press) => pressing(&painter, area, *press, time),
        Picture::Lift(lift) => lifting(&painter, area, *lift, time),
    }
}

fn finger(painter: &Painter, at: Pos2) {
    painter.circle(at, 5.0, FINGER, Stroke::new(1.0, Color32::BLACK));
}

/// `push` is how far the knob is from the center, up to 1 each way.
fn joystick(painter: &Painter, center: Pos2, push: Vec2, touching: Option<Pos2>) {
    let radius = PICTURE_HEIGHT / 2.0 - 3.0;
    painter.circle(center, radius, WELL, Stroke::new(2.5, ACCENT));
    painter.circle_filled(center + push * radius * 0.45, radius * 0.4, BUTTON);
    if let Some(at) = touching {
        finger(painter, at);
    }
}

/// Draws the pad and its line, one button lit. Returns where the pad is.
fn pad(painter: &Painter, area: Rect, pad: &Pad, lit: Option<usize>) -> Rect {
    let shape = pad.size.width_mm / pad.size.height_mm;
    let height = area.height().min(area.width() / shape);
    let body = Rect::from_center_size(area.center(), Vec2::new(height * shape, height));
    painter.rect(body, 3.0, WELL, Stroke::new(1.0, EDGE), StrokeKind::Outside);
    for button in 0..pad.places.count() {
        let color = if lit == Some(button) { ACCENT } else { BUTTON };
        let rect = button_on(body, pad, button).shrink(0.8);
        painter.rect_filled(rect, 1.0, color);
    }
    body
}

/// Where a button is on a pad drawn at `body`.
pub fn button_on(body: Rect, pad: &Pad, button: usize) -> Rect {
    let rect = pad.places.rect(button).unwrap_or_default();
    let per_mm = body.size() / Vec2::new(pad.size.width_mm, pad.size.height_mm);
    Rect::from_min_max(
        body.min + Vec2::new(rect.left, rect.top) * per_mm,
        body.min + Vec2::new(rect.right, rect.bottom) * per_mm,
    )
}

fn playing(painter: &Painter, area: Rect, shown: &Pad, time: f32) {
    let button = shown.places.count() / 2;
    let pressing = (0.2..0.55).contains(&time);
    let body = pad(painter, area, shown, pressing.then_some(button));
    let (x, y) = (time * TAU).sin_cos();
    let radius = body.height() * 0.2;
    finger(painter, body.center() + Vec2::new(x, y) * radius);
    if pressing {
        finger(painter, button_on(body, shown, button).center());
    }
}

/// Three buttons in a row, and what the finger does to press the last one.
fn pressing(painter: &Painter, area: Rect, press: Press, time: f32) {
    let button = |index: usize| {
        let x = area.center().x + (index as f32 - 1.0) * 26.0;
        Rect::from_center_size(Pos2::new(x, area.center().y), Vec2::new(23.0, 28.0))
    };
    let target = button(1).center();
    let (lit, dim, touching) = match press {
        Press::Tap => {
            let down = (0.15..0.6).contains(&time);
            (down.then_some(1), None, down.then_some(target))
        }
        Press::DoubleTap => {
            let first = (0.1..0.25).contains(&time);
            let second = (0.4..0.75).contains(&time);
            let touching = (first || second).then_some(target);
            (second.then_some(1), first.then_some(1), touching)
        }
        Press::SlideAndLift => {
            let slide = ((time - 0.2) / 0.35).clamp(0.0, 1.0);
            let at = button(0).center().lerp(button(2).center(), slide);
            let under = (slide * 2.0).round() as usize;
            let down = (0.05..0.7).contains(&time);
            let lifted = (0.7..0.85).contains(&time);
            (
                lifted.then_some(2),
                down.then_some(under),
                down.then_some(at),
            )
        }
    };
    for index in 0..3 {
        let color = if lit == Some(index) { ACCENT } else { BUTTON };
        let edge = if dim == Some(index) {
            Stroke::new(2.0, ACCENT)
        } else {
            Stroke::NONE
        };
        painter.rect(button(index), 4.0, color, edge, StrokeKind::Inside);
    }
    if let Some(at) = touching {
        finger(painter, at);
    }
}

/// A finger pushes the stick and lifts; the stick stays or springs back.
fn lifting(painter: &Painter, area: Rect, lift: LiftBehavior, time: f32) {
    let push = (time / 0.2).min(1.0);
    let down = time < 0.5;
    let held = match lift {
        LiftBehavior::HoldPosition => 1.0,
        LiftBehavior::ReturnToCenter => (1.0 - (time - 0.5) / 0.08).clamp(0.0, 1.0),
    };
    let center = area.center() - Vec2::new(24.0, 0.0);
    let from = area.center() + Vec2::new(24.0, 10.0);
    let touching = down.then(|| from - Vec2::new(0.0, 20.0 * push));
    let up = Vec2::new(0.0, -push * held);
    joystick(painter, center, up, touching);
}
