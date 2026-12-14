# Master System and Game Gear games

msemu plays games for Sega's Master System, Mark III and Game Gear, from their `.sms` and `.gg`
files or a `.zip` with one in it. [Status](status.md) says what is implemented today, and
[Using msemu](using.md) covers controls, settings, and platforms.

## Where it comes from

msemu is **our own implementation, written from public documentation and tests**, and not a port of
another emulator. It rests on the research of **Charles MacDonald**, **SMS Power!** and its
contributors, **FluBBa**, **andete** and the openMSX team, **Texas Instruments**', **Zilog**'s and
**Yamaha**'s data sheets and manuals, and others. **One small part is ported:** the YM2413 FM
chip's built-in melodic and rhythm instruments are from **Mitsutaka Okazaki**'s emu2413 (MIT).
[The credits](../ATTRIBUTION.md) say what each did, and [how it was made](how-it-was-made.md) says
how.

## What we added

- **Its chips are exact to each cycle of the Z80 and each dot of the picture,** and still run late
  and in batches, with tests that the result is the same. The Z80 passes ZEXDOC and ZEXALL with
  every CRC that a Master System gives, and FluBBa's VDP Test shows "Ok." on all but four rows,
  where it and the documents disagree ([architecture](architecture.md),
  [the video chip](hw/vdp.md#testing-on-the-whole-machine)).
- **The Light Phaser, both paddles and the 3-D glasses.** The phaser sees the picture as the beam
  draws it (with an optional aiming crosshair), the paddle that games outside Japan look for is
  there beside the one sold in Japan, and a game for the glasses can be shown to one eye, side by
  side, or in red/cyan anaglyph ([the controllers](hw/controllers.md), [using msemu](using.md)).
- **The Game Gear in both of its modes,** with its screen's shrinking of a Master System picture as
  documented, plus optional 256x192 extended view, LCD color correction, and frame blending
  ([the Game Gear](hw/game-gear.md)).
- **The FM chip from measurements of a real one,** andete's, for the Japanese Master System and
  Mark III's music ([the FM chip](hw/fm.md)), with an override setting and independent FM/PSG mix
  controls. Its rhythm instruments use VRC7 drum patches as a placeholder guess.
- **It needs little:** on one core of a desktop computer, the optimized core ran in 0.61 of its
  earlier time across six benchmark runs (about 1/100 to 1/60 of one core for real time), and the
  whole standalone app used about 3.1% of one core ([performance](performance.md)).
