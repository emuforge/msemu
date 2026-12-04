# Status

What works today, and what does not. `ROADMAP.md` says what comes next.

Games run. In random samples of 36 Master System and 36 Game Gear cartridges from all regions, with
`msemu-dev` pressing buttons, 34 and 36 showed their title screens and went into play; the other two
are demos that showed little. No full run of the library has been made yet. Japanese games find the
FM unit and play their FM music.

- **The Z80 and the sound chip** are forge's, and sgemu's too: the Z80 passes SingleStepTests and z80test.
- **The video chips** have mode 4, the TMS modes, sprites, the counters and both interrupts, timed to
  the dot as far as documents say, and the Game Gear's screen in both of its modes (`docs/hw/vdp.md`).
- **The FM chip** follows andete's measurements (`docs/hw/fm.md`).
- **Mappers:** Sega's, Codemasters', Korean, MSX-style, Nemesis and Janggun.

## Commandments not kept yet

[What every core has to have](https://github.com/emuforge/harness/blob/main/guides/commandments.md),
and what is missing here. Take a row out when a test shows that it is kept.

| | Missing |
|---|---|
| 1 | the C API and libretro modes are forge-app's, and have not been tried |
| 4 | not tested with a gamepad by a person yet |
| 7 | determinism is by design, and not yet checked by a test that runs a game twice |
| 8 | no speed standard yet |
| 9 | no lab and no published results yet; the app has not been tested as a player sees it |

## Known gaps

- **The FM chip's rhythm sounds are silent:** the only values found that fit are from the VRC7's ROM,
  which is not used (`ATTRIBUTION.md`). Its melodic instruments are emu2413's estimates.
- **The balance of FM and PSG** is our choice (`FM_GAIN` in the core), not a measurement.
- **Boards:** our table is empty. Mappers are found from the Codemasters header and from the first
  write to the ROM. The 4 PAK and the newer Korean multicarts are not documented in what we read.
- **Controllers:** only the pad. The Light Phaser, Paddle, Sports Pad and 3-D Glasses are not there
  yet; the Sports Pad's protocol is not documented in what we read.
- **The Game Gear's link port** keeps what is written, and nothing is connected to it.
- **Without a BIOS,** a game finds only what `docs/hw/boot.md` says. TAS movies that start through a
  BIOS do not sync.
- Guesses are marked "guess" in the code; each chip's page lists its own.
