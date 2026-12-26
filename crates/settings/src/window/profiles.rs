//! The page that switches between profiles. They have numbers and pictures,
//! not names, so there is nothing to type.

use eframe::egui::{self, Vec2};
use padpilot_core::action_rpg::GameType;
use padpilot_core::config::Config;
use padpilot_core::profiles::Profiles;
use tracing::info;

use super::pages::heading;
use super::pictures::{self, Picture};
use super::preview::Preview;

const COLUMNS: usize = 3;

pub fn page(
    ui: &mut egui::Ui,
    config: &mut Config,
    profiles: &mut Profiles,
    deleted: &mut Option<Config>,
    preview: &mut Preview,
) {
    heading(ui, "Profiles");
    ui.label("Each one keeps its own game type, buttons and feel.");
    let shown: Vec<Config> = profiles.all().cloned().collect();
    let mut chosen = config.profile;
    for row in shown.chunks(COLUMNS) {
        ui.horizontal(|ui| {
            for profile in row {
                // The one in use may have changes that are not kept yet.
                let profile = if profile.profile == config.profile {
                    &*config
                } else {
                    profile
                };
                let picture = match profile.game_type {
                    GameType::Racing => Picture::Joystick,
                    GameType::ActionRpg => Picture::Pad(profile.action_rpg.pad(preview.pad)),
                };
                let text = format!("Profile {}", profile.profile);
                pictures::choice(ui, COLUMNS, &mut chosen, profile.profile, &text, &picture);
            }
        });
    }
    let mut switch_to = None;
    if chosen != config.profile {
        profiles.keep(config);
        switch_to = profiles.get(chosen, config.log_level);
    }
    ui.label(format!(
        "You are using profile {}. Every change you make is kept in it.",
        config.profile
    ));

    ui.add_space(6.0);
    let button = |ui: &mut egui::Ui, text: &str, enabled: bool| {
        let button = egui::Button::new(text).min_size(Vec2::new(178.0, 44.0));
        ui.add_enabled(enabled, button).clicked()
    };
    ui.horizontal(|ui| {
        if button(ui, "Copy this one", !profiles.is_full()) {
            switch_to = profiles.copy(config);
        }
        if button(ui, "Delete this one", shown.len() > 1)
            && let Some(next) = profiles.delete(config)
        {
            *deleted = Some(config.clone());
            switch_to = Some(next);
        }
    });
    if let Some(gone) = deleted.as_ref() {
        let text = format!("Bring profile {} back", gone.profile);
        if button(ui, &text, !profiles.is_full()) {
            profiles.keep(config);
            switch_to = profiles.restore(&Config {
                log_level: config.log_level,
                ..gone.clone()
            });
            *deleted = None;
        }
    }

    if let Some(next) = switch_to {
        info!(target: "settings", from = config.profile, to = next.profile, "profile changed");
        *config = next;
        preview.start_over();
    }
}
