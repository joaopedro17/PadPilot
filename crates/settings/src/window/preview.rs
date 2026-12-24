//! The large picture: the window exactly as it is drawn over the game. In
//! action RPGs, clicking a button there changes what it does, and free buttons
//! are put in their place.

use eframe::egui::{
    self, Color32, ColorImage, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};
use padpilot_core::action_rpg::{GameType, Placement};
use padpilot_core::config::Config;
use padpilot_core::fingers::Area;
use padpilot_core::free_buttons::FreeButtons;
use padpilot_core::gamepad::PadButton;
use padpilot_core::overlay::layout::{Layout, Pad};
use padpilot_core::overlay::model::Mode;
use padpilot_core::overlay::paint::{Canvas, Touches, paint};
use padpilot_core::stick::{Deflection, Point};
use padpilot_core::touchpad::PadSize;

use super::pictures::{ACCENT, button_on};

const WIDTH: f32 = 332.0;
const JOYSTICK_SIDE: f32 = 260.0;
const COLUMNS: usize = 4;
const REFUSED: Color32 = Color32::from_rgb(235, 90, 80);

pub struct Preview {
    pub pad: PadSize,
    /// The button whose action is being chosen.
    pub selected: usize,
    /// The last change did not fit.
    pub refused: bool,
    /// The free buttons given up for the line, to bring them back.
    pub discarded: Option<FreeButtons>,
    /// From the cursor to the center of the button being dragged.
    dragged: Option<Vec2>,
    /// What the picture was drawn for.
    drawn: Option<(Layout, TextureHandle)>,
}

impl Preview {
    pub fn new(pad: PadSize) -> Self {
        Self {
            pad,
            selected: 0,
            refused: false,
            discarded: None,
            dragged: None,
            drawn: None,
        }
    }

    /// For another profile: nothing is selected or can be undone in it yet.
    pub fn start_over(&mut self) {
        self.selected = 0;
        self.refused = false;
        self.discarded = None;
        self.dragged = None;
    }

    /// With `placing`, free buttons can be moved.
    pub fn show(&mut self, ui: &mut egui::Ui, config: &mut Config, placing: bool) {
        ui.set_width(WIDTH);
        let scale = ui.ctx().pixels_per_point();
        if config.game_type == GameType::Racing {
            self.picture(ui, Layout::new(JOYSTICK_SIDE, scale), Sense::hover());
            ui.label(RichText::new("Changes apply right away.").weak());
            return;
        }

        let pad = config.action_rpg.pad(self.pad);
        self.selected = self.selected.min(pad.places.count() - 1);
        let placing = placing && config.action_rpg.placement == Placement::Free;
        let sense = if placing {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let response = self.picture(ui, Layout::pad(pad, WIDTH, scale), sense);
        // The pad is drawn 2 units inside its picture.
        let body = response.rect.shrink(2.0);
        let per_mm = body.size() / Vec2::new(self.pad.width_mm, self.pad.height_mm);
        let on_pad = |at: Pos2| {
            let mm = (at - body.min) / per_mm;
            Point { x: mm.x, y: mm.y }
        };
        let size = self.pad;
        let button_at = |at: Pos2| match pad.places.area_at(on_pad(at), size) {
            Area::Button(button) => Some(button),
            Area::Character => None,
        };
        let center = |button| button_on(body, &pad, button).center();
        let pointed_at = response.hover_pos().and_then(button_at);
        if pointed_at.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let mut target = None;
        if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
        {
            match button_at(at) {
                Some(button) => {
                    self.selected = button;
                    self.refused = false;
                }
                None if placing => target = Some(at),
                None => {}
            }
        }
        if response.drag_started()
            && let Some(at) = ui.input(|input| input.pointer.press_origin())
            && let Some(button) = button_at(at)
        {
            self.selected = button;
            self.dragged = Some(center(button) - at);
        }
        if let (Some(offset), Some(at)) = (self.dragged, response.interact_pointer_pos()) {
            target = Some(at + offset);
        }
        if !response.dragged() {
            self.dragged = None;
        }
        if let Some(at) = target {
            let mut free = config.action_rpg.free_buttons(size);
            self.refused = !free.move_to(self.selected, on_pad(at), size);
            if !self.refused {
                config.action_rpg.free = Some(free);
            }
        }

        let outline = |rect: Rect, color| {
            let stroke = Stroke::new(2.5, color);
            ui.painter()
                .rect_stroke(rect, 5.0, stroke, StrokeKind::Inside);
        };
        let outline_button = |button, color| {
            outline(
                button_on(body, &pad, button).intersect(body.shrink(4.0)),
                color,
            );
        };
        if let Some(button) = pointed_at {
            outline_button(button, Color32::GRAY);
        } else if placing && let Some(at) = response.hover_pos() {
            // Where a click would put the button.
            let mut free = config.action_rpg.free_buttons(size);
            let fits = free.move_to(self.selected, on_pad(at), size);
            let button = button_on(body, &pad, self.selected);
            if fits {
                let moved = Pad {
                    places: free.places(size),
                    ..pad
                };
                outline(button_on(body, &moved, self.selected), ACCENT);
            } else {
                outline(Rect::from_center_size(at, button.size()), REFUSED);
            }
        }
        outline_button(self.selected, Color32::WHITE);

        if placing && self.refused {
            ui.colored_label(
                REFUSED,
                "No room there: buttons cannot overlap, and some space must stay free to run.",
            );
        } else if placing {
            ui.label("Click a button, then click its new place. What it does:");
        } else {
            ui.label("Click a button in the picture, then choose what it does:");
        }
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        ui.spacing_mut().button_padding = Vec2::new(2.0, 4.0);
        let width = (WIDTH - 6.0 * (COLUMNS - 1) as f32) / COLUMNS as f32;
        for row in PadButton::ALL.chunks(COLUMNS) {
            ui.horizontal(|ui| {
                for &action in row {
                    let current = pad.labels[self.selected] == action;
                    let text = RichText::new(title(action)).size(14.0);
                    let button =
                        egui::Button::selectable(current, text).min_size(Vec2::new(width, 40.0));
                    if ui.add(button).clicked() {
                        config.action_rpg.assign(self.selected, action, self.pad);
                    }
                }
            });
        }
        ui.label(RichText::new("Life is left on the D-pad. Changes apply right away.").weak());
    }

    /// Shows the window without its title bar.
    fn picture(&mut self, ui: &mut egui::Ui, layout: Layout, sense: Sense) -> egui::Response {
        if self
            .drawn
            .as_ref()
            .is_none_or(|(drawn, _)| *drawn != layout)
        {
            let image = render(&layout);
            let texture = ui
                .ctx()
                .load_texture("preview", image, TextureOptions::LINEAR);
            self.drawn = Some((layout, texture));
        }
        let bar = layout.title_bar_height() as f32;
        let (width, height) = (layout.width() as f32, layout.height() as f32);
        let size = Vec2::new(width, height - bar) / layout.scale();
        let (rect, response) = ui.allocate_exact_size(size, sense);
        if let Some((_, texture)) = &self.drawn {
            let below_bar = Rect::from_min_max(Pos2::new(0.0, bar / height), Pos2::new(1.0, 1.0));
            ui.painter()
                .image(texture.id(), rect, below_bar, Color32::WHITE);
        }
        response
    }
}

fn render(layout: &Layout) -> ColorImage {
    let (width, height) = (layout.width() as usize, layout.height() as usize);
    let mut pixels = vec![0; width * height];
    let mut canvas = Canvas {
        width,
        height,
        pixels: &mut pixels,
    };
    paint(
        &mut canvas,
        layout,
        Mode::Joystick,
        Deflection::NEUTRAL,
        &Touches::default(),
    );
    let colors = pixels
        .iter()
        .map(|pixel| {
            let [a, r, g, b] = pixel.to_be_bytes();
            Color32::from_rgba_premultiplied(r, g, b, a)
        })
        .collect();
    ColorImage::new([width, height], colors)
}

fn title(action: PadButton) -> &'static str {
    match action {
        PadButton::A => "A",
        PadButton::B => "B",
        PadButton::X => "X",
        PadButton::Y => "Y",
        PadButton::Lb => "LB",
        PadButton::Rb => "RB",
        PadButton::Lt => "LT",
        PadButton::Rt => "RT",
        PadButton::Life => "Life",
        PadButton::DpadRight => "D-pad right",
        PadButton::DpadUp => "D-pad up",
        PadButton::DpadDown => "D-pad down",
    }
}
