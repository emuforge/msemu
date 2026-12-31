# Status

What works today, and what does not, by part of the console and by app. [Roadmap](../ROADMAP.md)
says what comes next. What individual games do belongs in the
[compatibility database](https://emuforge.org/emulators/msemu/compatibility/), never here.

## The console

| Part | State |
|---|---|
| **Z80** | forge's `forge-z80`, shared with sgemu. Passes SingleStepTests and z80test in forge, and ZEXDOC and ZEXALL for the Master System on msemu with all 79 CRCs that a Master System gives ([Development](development.md#test-programs)) |
| **Memory and ports** | The memory map, port `$3E`, ports decoded by A7, A6, and A0, FM unit ports, and Game Gear ports `$00` to `$06` ([the Z80](hw/cpu.md)). The expansion and card slots are not emulated |
| **Cartridges** | Sega, Codemasters, Korean, and MSX-style mappers detected from headers and ROM writes (or overridden in settings), with battery-backed cartridge RAM saves. The Nemesis and Janggun mappers are implemented in code, but the board table that selects them is currently empty ([cartridges](hw/cartridges.md)) |
| **Video** | The 315-5124, 315-5246, and 315-5378: mode 4, TMS9918A legacy modes, sprites (with optional sprite-limit removal extra), counters, both interrupts, drawn lazily to the dot, and Game Gear's screen in both modes. FluBBa's VDP Test shows "Ok." on every row except four where it and the documents disagree ([the video chip](hw/vdp.md#testing-on-the-whole-machine)) |
| **PSG** | forge's `forge-sn76489`, Sega's variant, with Game Gear stereo ([sound](hw/sound.md)) |
| **FM** | forge's `forge-ym2413` from andete's measurements, enabled by default on Japanese Master System and Mark III (or overridden via setting). Melodic instruments are emu2413's estimates, and **rhythm instruments are a guess** (VRC7 drum patches via `forge-opll-patches`; [the FM chip](hw/fm.md)) |
| **Sound mix** | Port `$F2` and linear interpolation mixing of both chips, with an unmeasured default balance (`FM_GAIN`) and optional FM/PSG volume extras ([sound](hw/sound.md#the-mix)) |
| **Controllers** | Control pad, Light Phaser (with optional crosshair), Japanese HPD-200 Paddle and export paddle, Pause (`/NMI`) and Reset buttons, and SegaScope 3-D glasses eye tracking with one-eye, Side-by-Side, and Anaglyph display modes ([controllers](hw/controllers.md)). No Sports Pad |
| **Game Gear** | Both screen modes, ports, stereo, and optional 256x192 extended view; the link port keeps written values with nothing at the other end ([the Game Gear](hw/game-gear.md)) |
| **Consoles and regions** | All six models, NTSC and PAL, region detection, and `Auto` selection from file extension and header ([the consoles](hw/consoles.md)) |
| **Start** | Built-in startup state initializes the console directly to the cartridge without external BIOS files ([starting without a BIOS](hw/boot.md)) |
| **Savestates** | Full machine state via `forge-state` (`MSCO` v1, `MSBS` v2 with v1 compatibility, `CART` v1, `SVDP` v1, `SN76` v1, optional `OPLL` v1; [Savestates](savestates.md)) |

## The app

| App | Crate | State |
|---|---|---|
| Standalone app | `apps/msemu` | Implemented on `forge-app`: Linux (x86-64/arm64, glibc/musl), macOS (universal), iOS (arm64), Windows (x86-64), Android (arm64); overlay menu, 2 players, mouse/stick pointing devices, 10 savestate slots, `--control`, `--core`, and default-built extras ([Using msemu](using.md)) |
| Libretro and `forge-c` core | `apps/msemu-libretro` | Implemented: single `cdylib` dual-exporting libretro (`retro_*`) and emuforge `forge-c` C ABI (`emuforge_*`) with embedded icon, controller layout/SVG assets, and game identification |
| WebAssembly core | `apps/msemu-wasm` | Implemented on `forge-wasm`: zero-import `wasm32` module with JS/TS bindings and native `.zip` / `.sms` / `.gg` loading |
| Developer CLI | `apps/msemu-dev` | Implemented: headless `run`, `shot`, `verify`, `core`, and `reload` commands for testing and build-to-build comparison |
| Compatibility lab | `apps/msemu-lab` | Implemented on `forge-sweep`: unattended sweeps, playtesting sessions (`play`), determinism/savestate checks (`steady`), and result packing |

## Commandments not kept yet

Against [emuforge's ten commandments](https://github.com/emuforge/harness/blob/main/guides/commandments.md):

| | Missing |
|---|---|
| 2. One binary | Standalone binaries and `apps/msemu-libretro` dynamic libraries are packaged separately by forge's release scripts rather than as one single-file binary on every platform |
| 4. Controls | Full human gamepad playtest across all peripherals (pad, Light Phaser, paddles) is still ongoing |
| 5. The base | Rewind is not wired in `forge-app` yet |
| 8. A standard build and speed | No automated CI speed benchmark gate yet; whole-app timings with audio and on modest hardware have not been measured ([Performance](performance.md)) |
| 9. Tested in every mode | CI has no commercial game ROMs, so end-to-end game tests, `--core`, libretro, and `SEGA8_TESTS` suites run locally rather than in CI |

## Known gaps

- **YM2413 rhythm instruments are a guess:** they use the three drum patches from the VRC7 ROM via
  `forge-opll-patches` (`ATTRIBUTION.md`) because no public measurement of the YM2413's own rhythm
  patches was found. Its melodic instruments are emu2413's estimates.
- **FM-to-PSG stock balance** is an unmeasured choice (`FM_GAIN = 8`), and analog output filtering
  or Master System II audio clipping is not emulated.
- **Board table:** our board override table is currently empty; mappers are detected from the
  Codemasters header and the first ROM write (or chosen manually via the Mapper setting). 4 PAK and
  newer Korean multicart boards are not documented in our sources.
- **Controllers:** Sports Pad, Handle Controller, and Rapid Fire Unit protocols are not documented
  in our sources. Light Phaser sensor size, latency, and brightness threshold are guesses fitted to
  observed game behavior ([controllers](hw/controllers.md#what-no-document-says-and-is-a-guess)).
- **Game Gear link port:** ports `$01` to `$05` hold written values, with nothing connected at the
  other end.
- **Startup without BIOS:** games see the documented post-boot register and RAM state
  ([starting without a BIOS](hw/boot.md)). TAS movies recorded starting through an original console
  BIOS will not sync.
- Guesses are marked with the word "guess" in code comments; each hardware page lists its own.
