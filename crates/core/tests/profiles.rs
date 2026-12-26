//! Several setups to choose from, kept by number.

use padpilot_core::action_rpg::{GameType, PadSettings, Placement};
use padpilot_core::config::{Config, LogLevel, TEMPLATE};
use padpilot_core::profiles::{MAX_PROFILES, Profiles};
use padpilot_core::stick::{LiftBehavior, StickSettings};
use padpilot_core::touchpad::PadSize;

fn racing(profile: usize, travel: f32) -> Config {
    Config {
        profile,
        stick: StickSettings::new(LiftBehavior::HoldPosition, travel, 0.03).unwrap(),
        ..Config::default()
    }
}

fn rpg(profile: usize) -> Config {
    let mut action_rpg = PadSettings {
        placement: Placement::Free,
        ..PadSettings::default()
    };
    action_rpg.free = Some(action_rpg.free_buttons(PadSize::TYPICAL));
    Config {
        profile,
        game_type: GameType::ActionRpg,
        action_rpg,
        ..Config::default()
    }
}

fn numbers(profiles: &Profiles) -> Vec<usize> {
    profiles.all().map(|config| config.profile).collect()
}

#[test]
fn a_settings_file_from_before_profiles_is_profile_1() {
    let old = Config::parse("[stick]\nfull_travel_mm = 9\n").unwrap();
    assert_eq!(old.profile, 1);
    let mut profiles = Profiles::parse("").unwrap();
    assert_eq!(numbers(&profiles), []);
    profiles.keep(&old);
    assert_eq!(profiles.all().collect::<Vec<_>>(), [&old]);
}

#[test]
fn the_settings_file_says_which_profile_it_is() {
    let text = racing(4, 7.0).write_into(TEMPLATE);
    assert_eq!(Config::parse(&text).unwrap().profile, 4);
    for bad in ["0", "7", "-1", "\"two\""] {
        let err = Config::parse(&format!("[game]\nprofile = {bad}\n")).unwrap_err();
        assert!(err.to_string().contains("profile"), "{bad}: {err}");
    }
}

#[test]
fn every_profile_reads_back_as_it_was() {
    let mut profiles = Profiles::default();
    for config in [racing(1, 7.5), rpg(3), racing(6, 12.0)] {
        profiles.keep(&config);
    }
    let text = profiles.write();
    let read = Profiles::parse(&text).unwrap();
    assert_eq!(read, profiles, "{text}");
    assert_eq!(numbers(&read), [1, 3, 6]);
    assert_eq!(read.get(3, LogLevel::Info), Some(rpg(3)));
    assert_eq!(read.get(2, LogLevel::Info), None);
    assert_eq!(read.get(0, LogLevel::Info), None);
    assert_eq!(read.get(7, LogLevel::Info), None);
}

#[test]
fn the_log_level_is_shared_by_all() {
    let mut profiles = Profiles::default();
    let mut config = racing(2, 8.0);
    config.log_level = LogLevel::Trace;
    profiles.keep(&config);
    assert!(!profiles.write().contains("level"));
    assert_eq!(Profiles::parse(&profiles.write()).unwrap(), profiles);
    let read = profiles.get(2, LogLevel::Debug).unwrap();
    assert_eq!(read.log_level, LogLevel::Debug);
    assert_eq!(read.stick, config.stick);
}

#[test]
fn a_copy_starts_the_same_and_changes_on_its_own() {
    let mut profiles = Profiles::default();
    // The last change is not kept yet when the copy is made.
    let current = racing(1, 5.0);
    let mut copy = profiles.copy(&current).unwrap();
    assert_eq!(
        copy,
        Config {
            profile: 2,
            ..current.clone()
        }
    );
    copy.stick = StickSettings::default();
    profiles.keep(&copy);
    assert_eq!(profiles.get(1, LogLevel::Info), Some(current));
    assert_eq!(profiles.get(2, LogLevel::Info), Some(copy));
}

#[test]
fn copies_take_the_first_free_number_until_there_is_none() {
    let mut profiles = Profiles::default();
    let mut current = racing(3, 5.0);
    for expected in [1, 2, 4, 5, 6] {
        assert!(!profiles.is_full());
        current = profiles.copy(&current).unwrap();
        assert_eq!(current.profile, expected);
    }
    assert!(profiles.is_full());
    assert_eq!(numbers(&profiles).len(), MAX_PROFILES);
    let before = profiles.clone();
    assert_eq!(profiles.copy(&current), None);
    assert_eq!(profiles, before);
}

#[test]
fn deleting_keeps_the_other_numbers_and_moves_to_the_nearest() {
    let mut profiles = Profiles::default();
    for profile in [1, 2, 5] {
        profiles.keep(&racing(profile, 4.0 + profile as f32));
    }
    let next = profiles.delete(&racing(2, 6.0)).unwrap();
    assert_eq!(next, racing(1, 5.0));
    assert_eq!(numbers(&profiles), [1, 5]);
    let next = profiles.delete(&racing(1, 5.0)).unwrap();
    assert_eq!(next, racing(5, 9.0));
    // The last one stays.
    assert_eq!(profiles.delete(&racing(5, 9.0)), None);
    assert_eq!(numbers(&profiles), [5]);
}

#[test]
fn a_deleted_profile_comes_back_with_its_number_if_that_is_free() {
    let mut profiles = Profiles::default();
    profiles.keep(&racing(1, 5.0));
    profiles.keep(&racing(2, 6.0));
    profiles.delete(&racing(1, 5.0)).unwrap();
    assert_eq!(profiles.restore(&racing(1, 5.0)), Some(racing(1, 5.0)));
    assert_eq!(numbers(&profiles), [1, 2]);
    assert_eq!(profiles.restore(&racing(5, 8.0)), Some(racing(5, 8.0)));
    // Its number was taken in the meantime.
    assert_eq!(profiles.restore(&racing(1, 7.0)), Some(racing(3, 7.0)));
    assert_eq!(profiles.get(1, LogLevel::Info), Some(racing(1, 5.0)));
    for profile in [4, 6] {
        profiles.keep(&racing(profile, 5.0));
    }
    assert_eq!(profiles.restore(&racing(1, 7.0)), None);
}

#[test]
fn a_mistake_in_the_file_is_an_error_that_names_the_profile() {
    for bad in [
        "[profile_2.stick]\nfull_travel_mm = 0\n",
        "[profile_2.stick]\nspeed = 3\n",
        "profile_2 = 5\n",
    ] {
        let err = Profiles::parse(bad).unwrap_err().to_string();
        assert!(err.contains("profile_2"), "{bad}: {err}");
    }
    for bad in [
        "[profile_7.stick]\n",
        "[profile_0.stick]\n",
        "[mine]\n",
        "not toml",
    ] {
        assert!(Profiles::parse(bad).is_err(), "{bad}");
    }
}
