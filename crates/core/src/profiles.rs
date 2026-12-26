//! Several setups to choose from, `profiles.toml`. Only the settings window
//! reads it: the settings in use are always in `config.toml`, which also says
//! which profile they are.

use toml_edit::{DocumentMut, Item};

use crate::config::{Config, ConfigError, LogLevel};

pub const MAX_PROFILES: usize = 6;

const HEADER: &str = "\
# PadPilot profiles, written by the settings window. The one in use is also in
# config.toml; changes to it belong there.

";

/// Profiles keep their number for good, so one can be missing in between.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Profiles {
    slots: [Option<Config>; MAX_PROFILES],
}

impl Profiles {
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let file: toml::Table = toml::from_str(text).map_err(ConfigError::new)?;
        let mut profiles = Self::default();
        for (key, settings) in &file {
            let number = (1..=MAX_PROFILES).find(|&number| *key == key_of(number));
            let number =
                number.ok_or_else(|| ConfigError::new(format!("{key} is not a profile")))?;
            let mut config = toml::to_string(settings)
                .map_err(ConfigError::new)
                .and_then(|text| Config::parse(&text))
                .map_err(|err| ConfigError::new(format!("{key}: {err}")))?;
            config.profile = number;
            profiles.keep(&config);
        }
        Ok(profiles)
    }

    pub fn write(&self) -> String {
        let mut document = DocumentMut::new();
        for config in self.all() {
            let mut settings: DocumentMut = config.write_into("").parse().unwrap_or_default();
            // Shared by all profiles, and already in the key.
            settings.remove("log");
            if let Some(game) = settings["game"].as_table_mut() {
                game.remove("profile");
            }
            let mut table = settings.as_table().clone();
            table.set_implicit(true);
            document.insert(&key_of(config.profile), Item::Table(table));
        }
        format!("{HEADER}{document}")
    }

    /// Those that exist, by number.
    pub fn all(&self) -> impl Iterator<Item = &Config> {
        self.slots.iter().flatten()
    }

    pub fn is_full(&self) -> bool {
        self.slots.iter().all(Option::is_some)
    }

    /// The settings of a profile, with the log level that all share.
    pub fn get(&self, number: usize, log_level: LogLevel) -> Option<Config> {
        let kept = self.all().find(|config| config.profile == number)?;
        Some(Config {
            log_level,
            ..kept.clone()
        })
    }

    /// Keeps the settings in use as the profile they are.
    pub fn keep(&mut self, config: &Config) {
        let slot = config.profile.checked_sub(1);
        if let Some(slot) = slot.and_then(|slot| self.slots.get_mut(slot)) {
            *slot = Some(Config {
                log_level: LogLevel::default(),
                ..config.clone()
            });
        }
    }

    /// Makes a new profile from the settings in use. `None` when full.
    pub fn copy(&mut self, current: &Config) -> Option<Config> {
        self.keep(current);
        let number = self.free_number()?;
        Some(self.keep_as(number, current))
    }

    /// Deletes the profile in use. Returns the one to use instead: the
    /// nearest before it, else after it. `None`: it is the last, and stays.
    pub fn delete(&mut self, current: &Config) -> Option<Config> {
        let others = || self.all().map(|config| config.profile);
        let before = others().filter(|&number| number < current.profile).max();
        let after = others().find(|&number| number > current.profile);
        let next = self.get(before.or(after)?, current.log_level)?;
        self.slots[current.profile - 1] = None;
        Some(next)
    }

    /// Brings a deleted profile back, with another number if its own was
    /// taken. `None` when full.
    pub fn restore(&mut self, deleted: &Config) -> Option<Config> {
        let is_taken = self.all().any(|config| config.profile == deleted.profile);
        let number = if is_taken {
            self.free_number()?
        } else {
            deleted.profile
        };
        Some(self.keep_as(number, deleted))
    }

    fn free_number(&self) -> Option<usize> {
        let slot = self.slots.iter().position(Option::is_none)?;
        Some(slot + 1)
    }

    fn keep_as(&mut self, number: usize, config: &Config) -> Config {
        let config = Config {
            profile: number,
            ..config.clone()
        };
        self.keep(&config);
        config
    }
}

fn key_of(number: usize) -> String {
    format!("profile_{number}")
}
