# Status

What works today, and what does not, by part of the console and by feature. `ROADMAP.md` says what
comes next. What games do on msemu is not here: it is in [the compatibility
database](https://emuforge.org/emulators/msemu/compatibility/), with its evidence. No full run of the
library has been made yet.

## The console

| Part | State |
|---|---|
| **Z80** | forge's `forge-z80`, which sgemu uses too. It passes SingleStepTests and z80test in forge, and ZEXDOC and ZEXALL for the Master System on msemu, with all 79 CRCs that a Master System gives ([Development](development.md#test-programs)) |
| **Memory and ports** | The memory map, port $3E, the ports decoded by A7, A6 and A0, the FM unit's ports, the Game Gear's ports $00 to $06 ([the Z80](hw/cpu.md)). The expansion and card slots are never there |
| **Cartridges** | Sega's, Codemasters', Korean and MSX-style mappers, found from the Codemasters header and the first write to the ROM, with the cartridge's RAM kept as the game's save. The Nemesis and Janggun mappers are there, but only the table of boards chooses them, and it is empty ([cartridges](hw/cartridges.md)) |
| **Video** | The 315-5124, 315-5246 and 315-5378: mode 4, the TMS9918A's modes, sprites, the counters and both interrupts, drawn lazily to the dot, and the Game Gear's screen in both of its modes. FluBBa's VDP Test shows "Ok." on every row but four, where it and the documents disagree ([the video chip](hw/vdp.md#testing-on-the-whole-machine)) |
| **PSG** | forge's `forge-sn76489`, Sega's kind, with the Game Gear's stereo ([sound](hw/sound.md)) |
| **FM** | The YM2413 from andete's measurements, on the Japanese Master System and the Mark III. Its melodic instruments are emu2413's estimates, and **its rhythm instruments a guess**, the VRC7's ([the FM chip](hw/fm.md)) |
| **Sound mix** | Port $F2 and the mix of both chips, with a balance that is our choice ([sound](hw/sound.md#the-mix)) |
| **Controllers** | The pad, the Light Phaser, the Paddle sold in Japan and the paddle that export games look for, the pause and reset buttons, and the 3-D glasses' writes, with an option to show one eye ([controllers](hw/controllers.md)). No Sports Pad |
| **Game Gear** | Both modes, its ports, its stereo; the link port keeps what is written, with nothing at the other end ([the Game Gear](hw/game-gear.md)) |
| **Consoles and regions** | The six consoles, NTSC and PAL, region detection, and "Auto" from the header ([the consoles](hw/consoles.md)) |
| **Start** | No BIOS: our own start leaves what the documents say a game finds ([starting without a BIOS](hw/boot.md)) |
| **Savestates** | The whole console, through forge's `forge-state`; the bus's section is at version 2, and version 1 is still read |

## The app

The app is forge's, with what msemu says of its consoles: the buttons, the settings (Console, Video,
Port 1 and Port 2, and the 3-D glasses' one eye) and the devices that the mouse and the right stick
drive. [Features](features.md) has the whole base, row by row.

## Commandments not kept yet

[What every core has to have](https://github.com/emuforge/harness/blob/main/guides/commandments.md),
and what is missing here. Take a row out when a test shows that it is kept.

| | Missing |
|---|---|
| 1 | msemu does not export the C API yet (forge's `forge-c` has it). `--core` and the libretro core are forge's, and have not been tried with msemu |
| 4 | not tested with a gamepad by a person yet |
| 5 | rewind, which forge does not have yet |
| 7 | determinism is by design, and not yet checked by a test that runs a game twice (`msemu-lab steady` can compare two runs) |
| 8 | no speed standard yet, and the app has not been measured in use ([performance](performance.md)) |
| 9 | no published results and no published binary yet; no movies; the app has not been tested as a player sees it |

## Known gaps

- **The FM chip's rhythm instruments are a guess:** they are the three drum instruments in the VRC7's
  ROM, as emu2413 has them (`ATTRIBUTION.md`). No measurement of the YM2413's own was found. Its
  melodic instruments are emu2413's estimates.
- **The balance of FM and PSG** is our choice (`FM_GAIN` in the core), not a measurement. The analogue
  side of each console (filters, the Master System II's clipping) is not emulated.
- **Boards:** our table is empty. Mappers are found from the Codemasters header and from the first
  write to the ROM. The 4 PAK and the newer Korean boards with many games are not documented in what we
  read.
- **Controllers:** the Sports Pad's protocol is not documented in what we read; the Handle Controller
  and the Rapid Fire Unit have no description. The Light Phaser's size, latency and brightness are
  guesses fitted to what games do ([controllers](hw/controllers.md#what-no-document-says-and-is-a-guess)).
- **The Game Gear's link port** keeps what is written, and nothing is connected to it.
- **Without a BIOS,** a game finds only what [starting without a BIOS](hw/boot.md) says. TAS movies that
  start through a BIOS do not sync.
- Guesses are marked "guess" in the code; each part's page lists its own.
