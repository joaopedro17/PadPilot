//! The pages with the settings of a profile, and the log.

use std::ops::RangeInclusive;

use eframe::egui::{self, RichText, Vec2};
use padpilot_core::action_rpg::{BUTTONS, GameType, LINE_WIDTH_MM, PadSettings, Placement, Press};
use padpilot_core::config::{Config, LogLevel};
use padpilot_core::fingers::Side;
use padpilot_core::stick::{LiftBehavior, StickSettings};

use super::pictures::{self, Picture};
use super::preview::Preview;

/// Larger ones, from a line, can be made smaller here.
const SIDE_SHOWN_MM: RangeInclusive<f32> = 8.0..=60.0;
const TRAVEL_MM: RangeInclusive<f32> = 3.0..=30.0;
const DEAD_ZONE_PERCENT: RangeInclusive<f32> = 0.0..=30.0;
const ACCELERATION_PERCENT: RangeInclusive<f32> = 0.0..=100.0;

pub enum Action {
    OpenLogs,
    RestoreDefaults,
}

pub fn layout(ui: &mut egui::Ui, config: &mut Config, preview: &mut Preview) {
    let size = preview.pad;
    heading(ui, "Game type");
    ui.horizontal(|ui| {
        let game = &mut config.game_type;
        let pad = config.action_rpg.pad(size);
        pictures::choice(ui, 2, game, GameType::Racing, "Racing", &Picture::Joystick);
        let picture = Picture::Playing(pad);
        pictures::choice(ui, 2, game, GameType::ActionRpg, "Action RPG", &picture);
    });
    if config.game_type == GameType::Racing {
        ui.add_space(8.0);
        ui.label("One finger steers a round joystick, for racing games.");
        return;
    }

    let current = config.action_rpg;
    let pad = &mut config.action_rpg;
    let with = |change: &dyn Fn(&mut PadSettings)| {
        let mut changed = current;
        change(&mut changed);
        Picture::Pad(changed.pad(size))
    };

    heading(ui, "Where the buttons are");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let line = |side| (Placement::Line, side);
        let mut chosen = match pad.placement {
            Placement::Line => line(pad.side),
            // Any side: only the placement counts.
            Placement::Free => (Placement::Free, Side::Left),
        };
        let before = chosen;
        for (choice, text) in [
            (line(Side::Left), "Left"),
            (line(Side::Right), "Right"),
            (line(Side::Top), "Top"),
            (line(Side::Bottom), "Bottom"),
            ((Placement::Free, Side::Left), "Free"),
        ] {
            let picture = with(&|pad| {
                pad.placement = choice.0;
                if choice.0 == Placement::Line {
                    pad.side = choice.1;
                }
            });
            pictures::choice(ui, 5, &mut chosen, choice, text, &picture);
        }
        if chosen != before {
            preview.refused = false;
            pad.placement = chosen.0;
            if chosen.0 == Placement::Line {
                pad.side = chosen.1;
            }
        }
    });
    if pad.placement == Placement::Free {
        free_buttons(ui, pad, preview);
        return;
    }

    heading(ui, "How many buttons");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let most = pad.most_in_line(size);
        let mut chosen = pad.buttons.min(most);
        let before = chosen;
        for buttons in *BUTTONS.start()..=most {
            let picture = with(&|pad| pad.buttons = buttons);
            let text = buttons.to_string();
            pictures::choice(ui, BUTTONS.count(), &mut chosen, buttons, &text, &picture);
        }
        if chosen != before {
            pad.buttons = chosen;
        }
    });

    heading(ui, "Button size");
    ui.horizontal(|ui| {
        for (bigger, text) in [(false, "All the same"), (true, "Bigger A")] {
            let picture = with(&|pad| pad.bigger_a = bigger);
            pictures::choice(ui, 2, &mut pad.bigger_a, bigger, text, &picture);
        }
    });

    heading(ui, "Width of the line");
    slider(ui, &mut pad.line_width_mm, LINE_WIDTH_MM, 1.0, |mm| {
        format!("{mm:.0} mm")
    });
}

/// The button selected in the large picture, and adding and removing.
fn free_buttons(ui: &mut egui::Ui, pad: &mut PadSettings, preview: &mut Preview) {
    let size = preview.pad;
    let mut free = pad.free_buttons(size);
    let Some(place) = free.all().get(preview.selected).map(|button| button.place) else {
        return;
    };
    let (mut width, mut height) = (place.width(), place.height());
    let mut resized = false;

    heading(ui, "Size of the selected button");
    ui.spacing_mut().slider_width = 270.0;
    for (name, mm) in [("wide", &mut width), ("high", &mut height)] {
        // The slider rounds what it is given; that is not a change yet.
        let (min, max) = (*SIDE_SHOWN_MM.start(), *SIDE_SHOWN_MM.end());
        let before = mm.round().clamp(min, max);
        let mut shown = before;
        slider(ui, &mut shown, SIDE_SHOWN_MM, 1.0, |mm| {
            format!("{mm:.0} mm {name}")
        });
        if shown != before {
            *mm = shown;
            resized = true;
        }
    }
    let mut fits = resized.then(|| free.resize(preview.selected, width, height, size));

    heading(ui, "How many buttons");
    let count = free.all().len();
    ui.horizontal(|ui| {
        let button = |ui: &mut egui::Ui, text: &str, enabled: bool| {
            let button = egui::Button::new(text).min_size(Vec2::new(178.0, 44.0));
            ui.add_enabled(enabled, button).clicked()
        };
        if button(ui, "Add a button", count < *BUTTONS.end()) {
            let added = free.add(size);
            if added {
                preview.selected = count;
            }
            fits = Some(added);
        }
        if button(ui, "Remove this one", count > *BUTTONS.start()) {
            fits = Some(free.remove(preview.selected));
        }
    });
    if let Some(fits) = fits {
        preview.refused = !fits;
        if fits {
            pad.free = Some(free);
        }
    }
    ui.add_space(6.0);
    let wide = |ui: &mut egui::Ui, text: &str| ui.add_sized([366.0, 44.0], egui::Button::new(text));
    if pad.free.is_some() {
        if wide(ui, "Start again from the line").clicked() {
            preview.discarded = pad.free.take();
            preview.refused = false;
        }
    } else if preview.discarded.is_some() && wide(ui, "Bring my buttons back").clicked() {
        pad.free = preview.discarded.take();
        preview.refused = false;
    }
}

pub fn feel(ui: &mut egui::Ui, config: &mut Config) {
    // Everything fits without scrolling.
    ui.spacing_mut().item_spacing.y = 6.0;
    let is_racing = config.game_type == GameType::Racing;
    if !is_racing {
        let press = &mut config.action_rpg.press;
        heading(ui, "How to press a button");
        ui.horizontal(|ui| {
            for (choice, text) in [
                (Press::Tap, "Single tap"),
                (Press::DoubleTap, "Double tap"),
                (Press::SlideAndLift, "Slide and lift"),
            ] {
                pictures::choice(ui, 3, press, choice, text, &Picture::Press(choice));
            }
        });
        ui.label(match press {
            Press::Tap => "Stays pressed until you lift your finger.",
            Press::DoubleTap => "Touch twice. Avoids presses by accident.",
            Press::SlideAndLift => "Presses where you lift. Cannot be held down.",
        });
    }

    // Each game type has its own.
    let stick = if is_racing {
        &mut config.stick
    } else {
        &mut config.action_rpg.stick
    };
    let mut lift = stick.lift_behavior();
    let mut travel = stick.full_travel();
    let mut dead_zone = stick.dead_zone() * 100.0;
    let mut acceleration = stick.acceleration() * 100.0;

    heading(ui, "When you lift your finger");
    let texts = if is_racing {
        ["Spring back", "Hold position"]
    } else {
        ["Stop", "Keep running"]
    };
    ui.horizontal(|ui| {
        for (choice, text) in [LiftBehavior::ReturnToCenter, LiftBehavior::HoldPosition]
            .into_iter()
            .zip(texts)
        {
            pictures::choice(ui, 2, &mut lift, choice, text, &Picture::Lift(choice));
        }
    });

    heading(ui, "Sensitivity");
    ui.label("Finger travel to reach 100%. Smaller is sharper.");
    slider(ui, &mut travel, TRAVEL_MM, 0.5, |mm| format!("{mm:.1} mm"));

    if !is_racing {
        heading(ui, "Acceleration");
        ui.label("The further you slide, the more it counts.");
        slider(
            ui,
            &mut acceleration,
            ACCELERATION_PERCENT,
            5.0,
            |percent| {
                if percent == 0.0 {
                    "Off".to_owned()
                } else {
                    format!("{percent:.0} %")
                }
            },
        );
    }

    heading(ui, "Dead zone");
    if is_racing {
        ui.label("The part around the center that does nothing.");
    }
    slider(ui, &mut dead_zone, DEAD_ZONE_PERCENT, 1.0, |percent| {
        format!("{percent:.0} %")
    });

    let changed = StickSettings::new(lift, travel, dead_zone / 100.0)
        .and_then(|changed| changed.with_acceleration(acceleration / 100.0));
    if let Ok(changed) = changed {
        *stick = changed;
    }
}

pub fn more(ui: &mut egui::Ui, config: &mut Config) -> Option<Action> {
    heading(ui, "Log detail");
    ui.label("Takes effect the next time PadPilot starts.");
    ui.horizontal_wrapped(|ui| {
        for (level, text) in [
            (LogLevel::Warn, "Problems"),
            (LogLevel::Info, "Normal"),
            (LogLevel::Debug, "Detailed"),
            (LogLevel::Trace, "Everything"),
        ] {
            let selected = config.log_level == level;
            let button = egui::Button::selectable(selected, text).min_size(Vec2::new(160.0, 44.0));
            if ui.add(button).clicked() {
                config.log_level = level;
            }
        }
    });
    ui.add_space(24.0);
    let mut action = None;
    for (text, asked) in [
        ("Open logs folder", Action::OpenLogs),
        ("Restore defaults", Action::RestoreDefaults),
    ] {
        if ui
            .add_sized([220.0, 44.0], egui::Button::new(text))
            .clicked()
        {
            action = Some(asked);
        }
    }
    action
}

pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(text).heading());
}

fn slider(
    ui: &mut egui::Ui,
    current: &mut f32,
    range: RangeInclusive<f32>,
    step: f64,
    text: impl Fn(f32) -> String,
) {
    ui.horizontal(|ui| {
        ui.add(
            egui::Slider::new(current, range)
                .step_by(step)
                .show_value(false),
        );
        ui.label(text(*current));
    });
}
