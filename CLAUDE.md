# ninjutso-rs

## Purpose
Linux configuration tools for Ninjutso gaming mice (GTK4 app, CLI, battery tray) talking to the device
over `hidraw`, with no vendor software. The current, published Rust port of the older `ninjutso` repo.
Verified on a Ninjutso Ten on Fedora 44 / KDE Plasma / Wayland; Sora V2/V3 paths are untested.

## Build/Test
    cargo build --release                         # all three binaries
    cargo build --release --no-default-features   # CLI only, no system deps
    cargo test
    ./install-desktop                            # after a release build: updates the copies in ~/.local/bin
Needs Rust 1.92+ and a C compiler (aws-lc, for TLS). GUI needs `gtk4-devel` (4.10+) and `libadwaita-devel`; the tray is pure Rust over D-Bus.

## Workflow
- Branch `main`. This repo is **PUBLIC** — commit locally, and push only with the user's explicit OK.
- Hardware behaviour is verified by the user on the real mouse; say what to check and wait.

- After a crate update, check for yanked releases and advisories (osv.dev), and hold back anything
  released in the last seven days. `ninjutso/scripts/check-dependencies` does the yank and age checks and
  shows the rule; this repo has no script for it yet.

## Gotchas
- The user's daily GUI and tray are this project's, installed in `~/.local/bin` by `install-desktop`
  (since 2026-12-25). The tray runs as the user unit
  `app-co.ninjutso.Configurator.Tray@autostart.service`; restart that after an update.
- zbus 6 has no blocking API: `src/tray.rs` makes one `zbus::block_on` per call. Never call it from a
  served D-Bus method (it panics); a zbus helper thread runs the connection between calls.
- ureq uses aws-lc on purpose: rustls deprecated its `ring` provider (no post-quantum key exchange).
- All builds share one app ID, so launching a GUI while another is open only raises the open window.
- Two Ninjutso repos exist; see "ninjutso vs ninjutso-rs" in the ClaudeInConcert hub `CLAUDE.md`.
  In short: the old `ninjutso/rust/` has ~2,000 lines of GUI/CLI integration tests this repo lacks (only `install.rs` is ported) —
  port that harness for lifetime/end-to-end bugs; check the old port before assuming a feature is missing.
- Don't run both projects' trays at once — they contend for the same hidraw node.
- Firmware flashing is deliberately unimplemented (see README).
- The GUI is a subset of the CLI (active DPI stage only; no lighting speed or online firmware check).
