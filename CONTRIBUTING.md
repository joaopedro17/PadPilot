# Contributing to PadPilot

Thanks for wanting to help. PadPilot is an accessibility tool, so every contribution is
measured against one question: does it still work for someone who controls the whole
computer with small movements on a touchpad? This guide covers how the code is laid out,
how to build and test it, and the few rules that keep it safe for the people who rely on
it.

## Reporting a problem

Open an issue and include:

- What you did, what you expected, and what happened.
- Roughly **when** it happened (the time of day is enough).
- The log files from that day, from `%LOCALAPPDATA%\PadPilot\logs`
  (`padpilot.*.log`, `watchdog.*.log` and `settings.*.log`). The settings window's
  **Open logs folder** button gets you there.
- Your touchpad and game, and whether the game runs windowed or fullscreen.

For delay or responsiveness problems, a telemetry recording helps most: run
`padpilot telemetry` (or `tools\windows\Record telemetry.cmd`), drive for a minute,
close the window, and attach the CSV file it names. It records, for every input event,
how long it waited and how long each step took.

## Project structure

```
crates/
  core/       all the logic, with no Windows code: tested on any system
    src/stick.rs         finger movement → stick position (sensitivity, acceleration, lift)
    src/fingers.rs       every finger and its job: the character, a button, or none
    src/free_buttons.rs  buttons placed by the user, and what keeps them apart
    src/presses.rs       fingers on the buttons → presses (tap, double tap, slide and lift)
    src/menu_buttons.rs  Menu and View in the title bar, held with the mouse
    src/taps.rs          which right-clicks come from playing and are ignored
    src/action_rpg.rs    the settings of the Action RPG game type
    src/gamepad.rs       stick and buttons → controller, for each game type
    src/touchpad.rs      decoding Precision Touchpad reports
    src/overlay/         window layout, behaviour per mode, and drawing
    src/config.rs        config.toml: reading, and writing while keeping comments
    src/profiles.rs      profiles.toml: the setups to choose from
    src/window_state.rs  window.toml: place, size, opacity
    src/watchdog.rs      what the watchdog does about what it hears
    examples/            preview.rs (renders the window), icon.rs (makes assets/)
  app/        padpilot.exe: Raw Input, ViGEmBus, the on-screen window
  watchdog/   padpilot-watchdog.exe
  settings/   padpilot-settings.exe (egui)
  logging/    log files and where PadPilot keeps its files
  icon/       build helper that embeds assets/padpilot.ico into the executables
tools/windows/  double-click launchers for testing on a Windows machine
```

Decisions live in `core`, as plain functions and types that tests can call directly.
The other crates are thin: they turn Windows messages into calls to `core` and carry
out what it returns. Keep it that way; a feature that needs a decision belongs in
`core` with its tests, and only the Windows calls go in `app`.

## Building

You need [Rust](https://rustup.rs) and [just](https://github.com/casey/just).

**On Linux or WSL**, the Windows executables are cross-compiled with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin):

```bash
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin just
just test    # every test that needs no hardware
just check   # rustfmt, and clippy with warnings as errors, for Linux and Windows
just build   # target/x86_64-pc-windows-msvc/release/*.exe
```

**On Windows**, `cargo test --workspace` and `cargo build --release` work directly.

To run PadPilot you need a Precision Touchpad and the
[ViGEmBus driver](https://github.com/nefarius/ViGEmBus/releases). The three executables
must sit in the same folder.

## Testing

### Automated

Behaviour is developed test first: write a test that fails for the reason you expect,
then the smallest change that makes it pass. Tests live in each crate's `tests/` folder
and call the code the way the program does, checking what a user would notice (where
the knob is, what the controller reports, which pixels are transparent), not how the
code gets there.

Before sending a change:

```bash
just check
just test
cargo mutants -p padpilot-core -f <the file you changed>   # cargo install cargo-mutants
```

[cargo-mutants](https://mutants.rs) plants small bugs in the code and checks that a test
catches each one. A surviving mutant usually means a missing test; cover it, or delete
the code if nothing needs it. Mutants that cannot change behaviour (for example in pure
shading arithmetic) are fine to leave.

### On Windows

Some things only a real touchpad and a real game can prove. `tools\windows` has a
launcher for each piece:

| Launcher | What it checks |
|---|---|
| `Test throttle.cmd` | The virtual controller: holds 50% throttle for 30 s. |
| `Test touchpad.cmd` | Touchpad input: logs every touch, move and lift. |
| `Test drive.cmd` | Touchpad to controller, without the window. |
| `Test overlay.cmd` | The joystick, with joystick mode ending after 10 s. |
| `Test pad.cmd` | The Action RPG window, whatever the settings say, with joystick mode ending after 2 minutes. |
| `Test freeze.cmd` | The watchdog: PadPilot freezes on purpose after 10 s in joystick mode. |
| `Record telemetry.cmd` | Normal use, recording input timing to a CSV file. |
| `PadPilot.cmd` | Normal use. |

Say in your pull request what you tested this way, and with which game.

## Rules for changes

### Safety

The person using PadPilot may have no other way to control the computer. A cursor that
stays locked, or a throttle or button that stays pressed, is the worst thing that can happen, so a
change must never weaken these:

- In Racing, right-click always leaves joystick mode.
- In Action RPG, right-click always leaves joystick mode once every finger is lifted. It is
  ignored only when it comes from a button, or while a finger was already down or
  running the character. Fingers the touchpad stops reporting count as lifted.
- Leaving joystick mode, for any reason, frees the cursor and returns the controller
  to neutral.
- Menu and View, the controller buttons in the title bar, are released when the click ends,
  the cursor leaves them, joystick mode starts, or the window is minimized or closed.
- Joystick mode ends when the game closes or another window comes to the front.
- The watchdog frees the cursor and ends PadPilot when the heartbeat stops. Anything
  that can block the window's thread for long (file access, waiting on another
  process) does not belong on it.
- Free buttons always leave a part of the touchpad large enough for the two-finger tap that
  leaves joystick mode.
- Nothing in joystick mode can close, move or resize the window.

If your change touches joystick mode, the cursor lock, the controller or the watchdog,
run `Test freeze.cmd` and confirm the car or character stops and the cursor is free.

### Accessibility

- Everything works with a touchpad alone: no keyboard shortcuts as the only way to do
  something, and no text fields that would need the on-screen keyboard.
- Click targets are large (about 40 px at 100% scaling, the settings window's buttons).
- The on-screen window never takes focus from the game.
- No setting assumes how far or how well someone can reach; choices are shown as pictures.
- Respect Windows display scaling: sizes in `core` are given at 100% and scaled.

### Code

- Platform-specific code stays in `app`, `watchdog`, `settings` and `logging`, so a
  macOS version can follow later.
- Every `unsafe` block has a `// SAFETY:` comment saying why it is sound.
- Outside data (touchpad reports, config files) is checked where it enters; past that
  point the types guarantee it is valid.
- Logging uses `tracing` with the component as `target` (`reader`, `stick`, `controller`,
  `overlay`, `watchdog`, `config`, `settings`). Per-event data goes at `trace`, never
  at `info`.

### Commits and pull requests

- Small commits, each one doing one thing, with a short message that says what changed
  (`Add opacity button`, `Hide the settings window through Windows when its close
  button is clicked`). The body, when needed, says why.
- One topic per pull request. Describe what changed, why, and how you checked it.

## Branches

- **`develop`** is where work comes together. Branch from it, and open pull requests
  against it.
- **`main`** only receives releases: when `develop` is ready, it is merged into `main`
  and the release is tagged there.

## Continuous integration

Every push to `main` or `develop`, and every pull request into them, runs
[CI](.github/workflows/ci.yml): on Linux, formatting, clippy and the logic tests; on
Windows, clippy, every test and a release build in three parallel jobs, the build's
executables attached to the run as an artifact. A pull request needs the `Linux` and
`Windows` checks to pass; `Windows` passes only when all three Windows jobs did.
[Mutation testing](.github/workflows/mutants.yml) runs weekly and can be started by hand
from the Actions tab.

CI builds with the Rust version in `rust-toolchain.toml` and the dependency versions in
`Cargo.lock` (`--locked`). Moving to a newer Rust is a change like any other: edit
`rust-toolchain.toml` and fix what clippy finds. Actions are pinned to commits, with the
version in a comment.

## Releasing

1. On `develop`, set the new version in the root `Cargo.toml` (through a pull request,
   like any change), and let CI pass.
2. Move `main` to that commit; no new commit is made:
   ```bash
   git switch main
   git merge --ff-only develop
   git push origin main
   git switch develop
   ```
3. On GitHub, **Releases → Draft a new release**: create the tag `vX.Y.Z` on `main`,
   write the notes, and publish.
4. Publishing runs CI on the tag, then one job per step: **Check version** (the tag is on
   `main` and matches `Cargo.toml`), **Third-party licenses**, **Package** (the zip, from
   the executables of **Windows build**) and **Attach to the release**. A few minutes
   later the release has `PadPilot-X.Y.Z-windows-x64.zip` and its SHA-256 checksum. The
   zip holds the three executables, the README, the licenses and
   `THIRD-PARTY-LICENSES.md`.

If a job fails, the release turns back into a draft, so nobody finds it without its zip.
For a temporary problem (a network error), open the run and choose **Re-run failed jobs**:
only that job runs again, and **Attach to the release** publishes the release once the
files are on it. If the cause is in the code or the version, fix it, delete the draft and
its tag, and release again from step 1.

A new crate with a license not yet in `about.toml`'s `accepted` list fails **Third-party
licenses**. Check that the license allows shipping in PadPilot, add it, and check locally
with `cargo about generate --fail about.hbs` (`cargo install cargo-about --features cli`).

## The icon

The icon is drawn by the same code that draws the joystick (`paint_icon` in
`crates/core/src/overlay/paint.rs`). After changing it, regenerate the files and rebuild:

```bash
cargo run -p padpilot-core --example icon
```

## License

By contributing, you agree that your contributions are licensed under the project's
terms: either the [Apache License 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT),
at your option.
