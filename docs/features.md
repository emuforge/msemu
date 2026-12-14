# Features

msemu implements the
[base](https://github.com/emuforge/harness/blob/main/guides/commandments.md#the-base) shared by
emuforge emulators alongside Master System, Mark III, and Game Gear hardware emulation. **State**
is *done*, *started*, *planned*, *to be surveyed*, or *not for this console* with the reason.

## The base

| Feature | State |
|---|---|
| Standalone app, `--control`, `--core`, `forge-c` C API (v0.2), libretro core, and WebAssembly core | done: standalone (`apps/msemu`), dual-export libretro + `forge-c` (`apps/msemu-libretro`), and zero-import Wasm (`apps/msemu-wasm`) are published on CI releases ([Releasing](releasing.md)) |
| Open games from file picker or command line | done: `.sms`, `.gg`, or `.zip` archives |
| Shared `forge-app` menu overlay: pause, savestates, controls, settings, reset, quit | done |
| Window, fullscreen, aspect ratio, integer scaling, VSync, FPS display, screenshots | done |
| Audio output and volume control | done |
| Gamepads on both ports (hot-plugged), keyboard port 1, mouse/right-stick for Light Phaser and Paddle | done |
| Standard emuforge button mapping, customizable in menu | done: core declares buttons and default bindings as data (1 south, 2 east, pause/Start on start, reset on select, paddle on right stick X) |
| Console saves (battery-backed cartridge RAM) | done: persisted once a game writes to cartridge RAM ([cartridges](hw/cartridges.md#the-games-saves)) |
| Ten savestate slots per game with thumbnails, `--state` boot, and exposed 8 KiB system RAM | done: versioned `forge-state` format ([Savestates](savestates.md)) |
| Settings persisted between runs and applied live where hardware allows | done: ports, crosshair, 3-D display, and extras apply live; Console, Video, FM sound, and Mapper apply on reset ([Using msemu](using.md#settings)) |
| Fast forward and rewind | started: fast forward is done (`Tab`); rewind is planned once wired in `forge-app` |
| 3D picture options (render scale, antialiasing, anisotropic filtering) | not for this console: 2D tile/sprite VDP |
| Widescreen setting | not for this console: no native widescreen mode |
| Rumble | not for this console: no controller rumbles |
| Disc speed | not for this console: cartridge console |
| CPU backend choice | not for this console: single cycle-exact Z80 implementation |
| Host performance-profile hold | not for this console: low CPU usage ([Performance](performance.md)) |

## The console's hardware

| Hardware | State |
|---|---|
| File formats: `.sms`, `.gg`, and `.zip` archives | done |
| Copier-headed ROM dumps (512-byte header) | not done: files are read as-is ([cartridges](hw/cartridges.md#the-file)) |
| Master System, Master System II, Japanese Master System, Mark III, Game Gear, Japanese Game Gear | done ([the consoles](hw/consoles.md)) |
| NTSC and PAL, Japan and export regions, `Auto` model detection | done (Game Gear runs NTSC) |
| Built-in startup state without external BIOS | done ([starting without a BIOS](hw/boot.md)) |
| Sega, Codemasters, Korean, and MSX-style mappers (auto-detected or manually selected) | done ([cartridges](hw/cartridges.md#how-a-mapper-is-found)) |
| Nemesis and Janggun mappers | started: implemented in code, waiting for board-table entries |
| 4 PAK and newer Korean multicart boards | to be surveyed: not described in our public sources |
| Battery-backed cartridge RAM | done |
| Sega Card slot | not done: card dumps load as cartridges |
| VDPs 315-5124, 315-5246, and 315-5378 (mode 4, TMS9918A legacy modes, Game Gear both modes) | done ([the video chip](hw/vdp.md)) |
| Sega SN76489 PSG with Game Gear stereo | done ([sound](hw/sound.md)) |
| YM2413 FM Sound Unit / Japanese Master System FM (with `Auto`/`On`/`Off` setting) | started: melodic and rhythm channels play; rhythm patches are a guess ([the FM chip](hw/fm.md)) |
| Control pad, Pause (`/NMI`), and Reset buttons | done |
| Light Phaser (with optional crosshair) | done: sensor size, latency, and brightness are guesses ([controllers](hw/controllers.md#the-light-phaser)) |
| Japanese Paddle (HPD-200) and export Paddle | done ([controllers](hw/controllers.md#the-paddle)) |
| SegaScope 3-D glasses eye tracking and one-eye mode | done ([controllers](hw/controllers.md#the-3-d-glasses)) |
| Sports Pad | planned: waiting for public protocol documentation |
| Handle Controller and Rapid Fire Unit | to be surveyed: not described in our public sources |
| Game Gear link port (Gear-to-Gear) | planned: registers retain values; no remote peer yet ([the Game Gear](hw/game-gear.md#the-link-port)) |
| Power Base Converter | not for this console: Mega Drive add-on |

## Extras

[Extras](https://github.com/emuforge/harness/blob/main/guides/commandments.md#extras) are optional
features outside the core hardware rules that plug in at the app layer (`apps/msemu/Cargo.toml`).
All extras below are built by default and do zero extra work when set to `Off` / `100%`:

| Extra | Feature flag | State |
|---|---|---|
| SMS 8 px left-column masking and overscan crop (`forge-extra-overscan`) | `overscan` | done |
| Game Gear extended 256x192 active viewport | `gg_extended` | done |
| Game Gear LCD color correction and frame blending (`forge-extra-lcd`) | `lcd` | done |
| NTSC analog filters: Color Bleed, Composite, S-Video, RGB (`forge-extra-ntsc`) | `ntsc` | done |
| VDP per-scanline sprite limit removal | `no_sprite_limit` | done |
| SegaScope 3-D compositing: Side-by-Side (8:3 aspect) and Red/Cyan Anaglyph | `glasses_3d` | done |
| Independent FM and PSG mix volume controls (`0%` to `200%`) | `audio_mix` | done |
| Custom shaders, cheats, HD texture packs | none | planned |
