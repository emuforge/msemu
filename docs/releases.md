# Releases

Release notes for versioned releases of msemu. For per-game test results and screenshots, see the
[compatibility database](https://emuforge.org/emulators/msemu/compatibility/).

## 0.1.2

Shared `forge` runtime upgrade bringing the new standalone mini-frontend pause menu, cross-platform
savestate handling, Android performance hints, and `wasmemu` WebAssembly runtime integration.

- **Shared mini-frontend pause menu:** standalone builds on desktop and mobile now use `forge-app`'s
  in-game pause overlay with 16-language localization (matching OS locale automatically), DPI-aware
  landscape and portrait layouts, savestate slot cards with thumbnails, and mouse, keyboard,
  gamepad, and touch navigation.
- **Cross-platform savestates:** `forge-state` and `forge-app` now support section peek/skip and
  `EMUFORG` auto-unpack for seamless savestate sharing across standalone, `emuforge` frontend,
  `emuserver`, and `wasmemu`.
- **Android performance hints:** picks up `forge-app`'s Android ADPF `APerformanceHint` frame-pacing
  hints.
- **WebAssembly and `wasmemu`:** integrates `forge`'s shared `emuforge-worker.mjs` runtime, 180 ms
  audio ring-buffer latency cap, `soundRate` reporting on every audio packet, `wasmemu-ui.wasm`
  overlay support, and automatic publishing to `wasmemu.emuforge.org`'s `stable` channel.
- **Developer CLI and docs:** `msemu-dev --help` now exits cleanly with status 0, `tools/check.sh`
  runs the `bins` verification step, and documentation covers the full emuforge ecosystem
  (`emuforge` frontend, `emuserver`, and `wasmemu`).

## 0.1.1

The same emulation as 0.1.0, with the newer shared app and core interface from `forge`.

- **Smaller downloads:** the Linux programs, libraries and AppImages have no debug information. CI keeps
  it apart, for reading crash reports.
- **Every button has a default key,** also one that a gamepad does not have.
- **For front ends:** core interface 0.3. A page is told the exact shape of the picture, so a game in a
  browser looks as it does in the app.
- **The app** looks at gamepads less often while there is none, which uses less of the processor.

## 0.1.0 - Alpha baseline

**Alpha baseline release.** msemu 0.1.0 is the first versioned baseline for Sega Master System,
Mark III, and Game Gear emulation in pure safe Rust (`#![forbid(unsafe_code)]` across the core and
chips), written from public hardware documentation and tests under MPL-2.0.

### Supported hardware and file formats

- **Consoles:** Master System (315-5124, export), Master System II (315-5246), Japanese Master
  System (315-5124 + YM2413 FM), Mark III (with FM Sound Unit), Game Gear (export), and Japanese
  Game Gear, in NTSC and PAL (Game Gear runs NTSC).
- **File formats:** `.sms` and `.gg` cartridge images, uncompressed or inside `.zip` archives.
- **Cartridge mappers:** Sega, Codemasters, Korean, and MSX-style mappers detected automatically
  from headers and ROM writes (or overridden in settings), with battery-backed cartridge RAM saves.
  Nemesis and Janggun mappers are implemented in code (board-table selection pending).
- **Video (`chip-sms-vdp`):** Cycle- and dot-exact 315-5124, 315-5246, and 315-5378 VDPs with
  mode 4, TMS9918A legacy modes, sprites, H/V counters, frame and line interrupts, and both Game
  Gear screen modes (native 160x144 window and scaled Master System mode).
- **Audio:** Sega SN76489 PSG (`forge-sn76489`, including Game Gear stereo) and Yamaha YM2413 FM
  chip (`forge-ym2413` with `forge-opll-patches` melodic estimates and VRC7 rhythm patches), mixed
  under port `$F2` control.
- **Controllers:** Control pads (ports 1 and 2), Pause (`/NMI`) and Reset buttons, Light Phaser
  (mouse aim + optional crosshair), Japanese HPD-200 Paddle and export Paddle (mouse or right
  stick), and SegaScope 3-D glasses eye tracking.
- **Startup:** Built-in clean-room startup state initializes the console directly to the cartridge
  without requiring external BIOS files.

### Published platforms and packaging

Matches `.github/workflows/ci.yml` and [Releasing](releasing.md):

- **Linux (`x86_64` and `aarch64`, both glibc 2.28+ and musl/Alpine):** standalone `.AppImage` and
  `.tar.gz`, `msemu-lab`, and dual-export libretro + `forge-c` core zips.
- **macOS (universal `arm64` + `x86_64`):** `msemu.app` bundle and dual-export libretro + `forge-c`
  core zip.
- **iOS (`arm64`):** unsigned/ad-hoc `.ipa` for sideloading and `forge-c` / libretro core framework.
- **Windows (`x86_64`):** portable `.zip` with static MSVC CRT (`msemu.exe` and
  `msemu_libretro.dll`) plus standalone libretro core zip.
- **Android (`arm64`):** signed `.apk` and dual-export libretro + `forge-c` core zip.
- **WebAssembly (`wasm32`):** zero-import `msemu.wasm` module with JS/TS bindings and native `.zip`
  / bare ROM loading.

### Core and app features

- Shared `forge-app` standalone overlay menu, ten savestate slots with thumbnails, fast forward,
  screenshots, customizable gamepad and keyboard bindings, `--control` socket, and `--core` mode.
- Versioned `forge-state` savestates (`MSCO` v1, `MSBS` v2 with v1 compatibility, `CART` v1,
  `SVDP` v1, `SN76` v1, optional `OPLL` v1) and exposed 8 KiB system RAM for front-end tools.
- Dual-export `apps/msemu-libretro` library exporting both `retro_*` and `emuforge_*` (v0.2) with
  embedded icon and controller layout assets.
- Default-built optional extras (zero cost when Off): SMS 8 px left-bar masking, overscan crop,
  Game Gear extended 256x192 screen, Game Gear LCD color correction and frame blending, NTSC
  composite/S-Video/RGB/color-bleed filters, sprite limit removal, SegaScope 3-D Side-by-Side and
  Anaglyph compositing, and independent FM/PSG volume mixing.
- Lazy dot-accurate VDP rendering, interrupt-deadline skipping, planar 8-pixel column decoding, and
  batched PSG/FM synthesis ([Performance](performance.md)).

### Known limitations

- YM2413 rhythm instruments use VRC7 drum patches as a placeholder guess, and the stock FM-to-PSG
  mix balance (`FM_GAIN`) is an unmeasured estimate.
- The board override table is currently empty; 4 PAK and newer Korean multicart mappers are not yet
  implemented.
- Sports Pad, Handle Controller, Rapid Fire Unit, and two-player Game Gear link-cable communication
  are not yet implemented; Light Phaser sensor size/latency/brightness values are guesses.
- Rewind is not yet wired in `forge-app`, and no automated CI speed benchmark gate exists yet.

### Documentation

- [Using msemu](using.md)
- [Status](status.md)
- [Features](features.md)
- [Architecture](architecture.md)
- [Savestates](savestates.md)
- [Releasing](releasing.md)
- [Attribution](../ATTRIBUTION.md)
- [Compatibility database](https://emuforge.org/emulators/msemu/compatibility/)

## 0.0.1

Initial pre-alpha milestone tagging `forge-c` v0.2 C API dual-export and controller layout asset
packaging in `apps/msemu-libretro`, along with standard Master System and Game Gear core options,
default-built extras, WebAssembly core support, and multi-platform CI releases.
