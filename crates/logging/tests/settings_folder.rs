use std::path::Path;

use padpilot_logging::settings_folder;

#[test]
fn a_build_being_tested_keeps_its_settings_apart() {
    let test = Path::new("/projects/PadPilot/target/x86_64-pc-windows-msvc/release/padpilot.exe");
    assert_eq!(settings_folder(test), "PadPilot test");
    let released = Path::new("/Downloads/PadPilot-1.0.0/padpilot.exe");
    assert_eq!(settings_folder(released), "PadPilot");
}
