# Using msemu

How to run games, configure controls and settings, manage savestates, and use msemu across
supported platforms.

## Starting a game

msemu opens Sega Master System, Mark III, and Game Gear cartridges in `.sms` or `.gg` format,
either uncompressed or inside a `.zip` archive.

- **Graphical picker:** start `msemu` with no arguments (from your desktop menu, Finder/Dock on
  macOS, or the app icon on Android/iOS) to open a file picker.
- **Command line:**

```sh
msemu path/to/game.sms [options]
msemu path/to/game.gg [options]
msemu path/to/game.zip [options]
```

A `.gg` file (or a `.zip` containing a `.gg` file) is detected as a Game Gear cartridge regardless
of its internal header. For `.sms` files, `Auto` selects the console model from the `TMR SEGA`
header region code (falling back to Master System II when no header is present).

Common command-line options (shared across `forge-app` emulators):

| Option | Effect |
|---|---|
| `--data-dir DIR` | Override the data folder (saves, states, settings, screenshots) |
| `--fullscreen` | Start in fullscreen and save the setting |
| `--volume N` | Set output volume (`0` to `100`) for this run |
| `--state N\|FILE` | Start directly from savestate slot `0`..`9` or a `.state` file |
| `--log LEVEL` | Log verbosity: `off`, `error`, `warn`, `info` (default), `debug`, `trace` |
| `--frames N` | Exit after `N` frames (for automated runs) |
| `--screenshot-at N` | Save a screenshot at frame `N` |
| `--screenshot-dir DIR` | Directory for screenshots (default: `screenshots/` in the data folder) |
| `--control[=PATH]` | Open a local Unix control socket alongside the window |
| `--core` | Run headless-menu mode driven by JSON over stdin/stdout for a front end |
| `--install-desktop` | Install the Linux desktop entry and icon in `~/.local/share` |
| `--install-libretro DIR` | Copy the libretro core library and `.info` file into `DIR` |
| `--version`, `--help` | Print build version/commit or command-line help |

## Controls

Up to two players are supported with USB/Bluetooth gamepads (hot-plugged through `gilrs`) and the
keyboard (port 1). Every binding can be customized from the menu's **Controls** page and is saved
to `controls.txt`.

### Emulator hotkeys

| Key / Input | Action |
|---|---|
| `F1`, `Escape`, or gamepad Guide button | Open or close the menu (pauses the game) |
| `F2` / `F4` | Save / load state in the current slot |
| `F6` / `F7` | Previous / next savestate slot (`0` to `9`) |
| `Tab` (hold) | Fast forward |
| `F11`, `Alt+Enter`, or double-click | Toggle fullscreen |
| `F12` | Save a JPEG screenshot |

**Reset game** in the menu presses the console's hardware Reset button for 6 frames on models that
have one (Master System, Japanese Master System, Mark III). The Master System II and Game Gear have
no reset button, so a reset restarts the loaded cartridge.

### Default controller mapping

| Gamepad (by position) | Keyboard | Master System / Game Gear |
|---|---|---|
| D-pad or left stick | Arrow keys or `W A S D` | Directional pad |
| South | `Z` | Button 1 |
| East | `X` | Button 2 |
| Start | `Enter` | Pause (Master System) / Start (Game Gear) |
| Select | `Backspace` | Reset button (Master System) |
| Right stick X | `paddle_left` / `paddle_right` (rebindable) | Paddle knob (when Paddle is plugged in) |

### Light Phaser and Paddle

Master System ports 1 and 2 can each be switched between **Control Pad**, **Light Phaser**,
**Paddle** (Japanese HPD-200), and **Paddle (export)** in the **Controls** menu. The Game Gear has
no external controller ports, so those settings are hidden on Game Gear.

- **Light Phaser:** the mouse aims across the picture, the left mouse button (or Button 1) pulls
  the trigger, and the right mouse button shoots away from the screen. Enable **Light Phaser
  crosshair** in the Controls menu to draw an aiming crosshair.
- **Paddle:** move the mouse horizontally across the picture or deflect the right analog stick to
  turn the knob; left mouse button or Button 1 presses the paddle button. Use **Paddle** on
  Japanese consoles and **Paddle (export)** for export games that read the export protocol.
- When both ports have pointing devices connected, the mouse drives the first port (Port 1).

## Settings

Press `F1`, `Escape`, or the gamepad Guide button in standalone mode to open the shared
`forge-app` mini-frontend pause menu. It supports gamepad, keyboard, mouse, and touch navigation
across 16 languages (matching the OS locale automatically), with DPI-aware landscape and portrait
layouts, ten savestate slot cards with thumbnails, and categorized display, audio, core, controls,
and touch settings.

The menu contains shared `forge-app` settings (Fullscreen, Aspect, Integer Scale, VSync, Show FPS,
Volume) plus the console and post-processing settings below (defined in `apps/msemu/src/lib.rs`).
Master System-only settings are hidden when running a Game Gear game, and Game Gear-only settings
are hidden when running a Master System or Mark III game.

### Hardware and controller settings

| Setting | Values (default first) | Applies | Scope |
|---|---|---|---|
| Console | Auto, Master System, Master System II, Master System (Japan), Mark III, Game Gear, Game Gear (Japan) | On reset | All |
| Video | NTSC, PAL | On reset | All (Game Gear always runs NTSC) |
| FM sound (YM2413) | Auto, On, Off | On reset | Master System / Mark III |
| Mapper | Auto, Sega, Codemasters, Korean, MSX | On reset | All |
| Port 1 | Control Pad, Light Phaser, Paddle, Paddle (export) | Immediately | Master System / Mark III |
| Port 2 | Control Pad, Light Phaser, Paddle, Paddle (export) | Immediately | Master System / Mark III |
| Light Phaser crosshair | Off, On | Immediately | Master System / Mark III |
| 3-D glasses: one eye | Off, Left, Right | Immediately | Master System / Mark III |

### Default-built extras

These optional extras are built into the standard app and core (`apps/msemu/Cargo.toml`) and do no
extra work when set to `Off` / `100%`:

| Setting | Values (default first) | Applies | Scope |
|---|---|---|---|
| Hide SMS left bar | Off, Hide 8px Left Bar | Immediately | Master System / Mark III |
| Overscan | Off, Vertical, Horizontal, Both | Immediately | Master System / Mark III |
| Extended screen (256x192) | Off, On | Immediately | Game Gear |
| LCD color correction | Off, Game Gear | Immediately | Game Gear |
| LCD frame blending | Off, Simple (50:50), Smart, LCD Ghosting | Immediately | Game Gear |
| NTSC filter | Off, Color Bleed (Dither Blend), Composite, S-Video, RGB | Immediately | All |
| Remove sprite limit | Off, On | Immediately | All |
| 3-D glasses mode | Off, Side-by-Side, Anaglyph (Red/Cyan) | Immediately | Master System / Mark III |
| FM volume | `0%` to `200%` in `10%` steps (default `100%`) | Immediately | Master System / Mark III |
| PSG volume | `0%` to `200%` in `10%` steps (default `100%`) | Immediately | All |

When **3-D glasses mode** is set to **Side-by-Side** on a 3-D game, msemu composites the left and
right eye frames side by side and switches the preferred aspect ratio to `8:3`.

## Data directory, saves, and savestates

Default location: `$XDG_DATA_HOME/msemu` (or `~/.local/share/msemu`) on Linux, standard app data
paths on macOS/Windows, and app-private storage on Android/iOS.

| Path | Contents |
|---|---|
| `settings.txt`, `controls.txt` | Saved menu settings and controller bindings (`name = value`) |
| `saves/<game id>.sav` | Battery-backed cartridge RAM (written once a game uses cartridge RAM) |
| `screenshots/` | Screenshots captured with `F12` |
| `states/<game id>/` | Ten savestate slots (`slotN.state` and `slotN.bmp` thumbnails) |

See [Savestates](savestates.md) for the exact savestate format and compatibility guarantees.

## Platform notes and the emuforge ecosystem

- **Linux (x86-64 and arm64, glibc and musl):** Published as `.AppImage` and `.tar.gz` archives
  plus standalone libretro/C core zips. Wayland, X11, and audio backends are loaded at run time.
- **macOS (universal arm64 + x86-64):** Unpack `msemu.app` from the `.zip`. Pre-releases are
  ad-hoc signed; allow the app once in System Settings > Privacy & Security or remove the
  quarantine attribute (`xattr -dr com.apple.quarantine /Applications/msemu.app`).
- **Windows (x86-64):** Portable `.zip` with static MSVC CRT (`msemu.exe` and `msemu_libretro.dll`).
- **Android (arm64):** Install the `.apk`. Picked files are opened through Android's document
  provider.
- **iOS (arm64):** Published as an unsigned/ad-hoc `.ipa` for sideloading and an iOS core
  framework archive (`-arm64-ios-core.zip`).
- **WebAssembly (`wasm32`) and [wasmemu](https://emuforge.org/web/):** Zero-import `msemu.wasm`
  module paired with `forge`'s shared `emuforge-worker.mjs` runtime and `wasmemu-ui.wasm`
  in-game overlay. Published automatically to the `stable` and `nightly` channels at
  `wasmemu.emuforge.org` for embedding with `<emuforge-player>` or bundling with `wasmemu-pack`.
- **[emuforge frontend](https://emuforge.org/frontend/):** Multi-system desktop and mobile app
  that fetches msemu's SHA-256-verified `forge-c` core on demand and shares battery saves and
  savestates with standalone builds.
- **[emuserver](https://emuforge.org/server/):** Self-hosted library server that plays your games
  in any browser via WebAssembly or streams them from the server, pairs with the emuforge app for
  native playback, and syncs saves and savestates across devices.
- **Libretro and `forge-c` front ends:** `apps/msemu-libretro` dual-exports both the libretro API
  (`retro_*`) and emuforge's native `forge-c` C ABI (`emuforge_*`) with embedded icon and
  controller layout assets. Use the platform `-libretro.zip` archive (which includes an installer
  script and `.info` file) or run `msemu --install-libretro DIR`.
