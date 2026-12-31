# msemu

msemu is a Sega Master System, Mark III, and Game Gear emulator core written in pure safe Rust,
part of [emuforge](https://emuforge.org).

These pages are built from the `docs/` folder of [the repository](https://github.com/emuforge/msemu)
at `main`. Per-game test results live in the
[compatibility database](https://emuforge.org/emulators/msemu/compatibility/), never in these pages.

## Ecosystem

msemu runs standalone and across the broader [emuforge](https://emuforge.org) ecosystem:

- **[emuforge frontend](https://emuforge.org/frontend/):** one multi-system app for Linux, macOS,
  Windows, Android, and iOS that downloads verified `forge-c` cores on demand and shares battery
  saves and savestates with standalone builds.
- **[emuserver](https://emuforge.org/server/):** self-hosted server for your own game library with
  in-browser play, server streaming, cross-device save sync, and pairing with the emuforge app.
- **[wasmemu](https://emuforge.org/web/):** embeddable WebAssembly player and static packager
  serving msemu's `stable` and `nightly` browser cores at `wasmemu.emuforge.org`.

## Using and building

- **[Using msemu](using.md)**: running games, controls (including Light Phaser and Paddle), menu
  settings, default-built extras, saves, and platform notes.
- **[Status](status.md)**: what console subsystems and apps are implemented, commandments
  remaining, and known gaps.
- **[Features](features.md)**: emuforge base features, Master System / Game Gear hardware coverage,
  and optional extras.
- **[Development](development.md)**: building, `tools/check.sh`, `msemu-dev`, `msemu-lab`, and
  external test programs.
- **[Releasing](releasing.md)**: CI workflows, published artifacts for each platform, and local
  release builds.
- **[Releases](releases.md)**: release notes for versioned releases.

## Design

- **[Architecture](architecture.md)**: crates, apps, clocks, frame loop, subsystem interactions,
  and lazy catch-up.
- **[Performance](performance.md)**: how the core stays cheap with identical output, and measured
  timings.
- **[Savestates](savestates.md)**: `forge-state` file wrapper, ordered sections and versions,
  validation, and layout tests.
- **[How it was made](how-it-was-made.md)**: owner decisions, agent work, verification methods, and
  caveats.

## Hardware and formats

- **[The hardware](hw/README.md)**: dedicated reference pages for [the Z80 and what it sees](hw/cpu.md),
  [cartridges and mappers](hw/cartridges.md), [the video chip](hw/vdp.md), [sound](hw/sound.md),
  [the FM sound chip](hw/fm.md), [the controllers](hw/controllers.md),
  [the Game Gear](hw/game-gear.md), [the consoles and regions](hw/consoles.md), and
  [starting without a BIOS](hw/boot.md).

msemu is our own implementation written from public hardware documentation and tests (with YM2413
built-in instruments ported from emu2413), licensed under the Mozilla Public License 2.0
([COPYING](../COPYING)). Full credits are in [Attribution](../ATTRIBUTION.md). No game, BIOS, or
other console data is included.
