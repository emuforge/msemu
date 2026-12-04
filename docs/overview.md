# Master System and Game Gear games

msemu plays games for Sega's Master System, Mark III and Game Gear, from their `.sms` and `.gg` files or
a `.zip` with one in it. It is being written: [Status](status.md) says what works.

## Where it comes from

msemu is **our own implementation, written from public documentation and tests**, and not a port of
another emulator. It rests on the research of **Charles MacDonald**, **SMS Power!** and its
contributors, **FluBBa**, **andete** and the openMSX team, **Texas Instruments**', **Zilog**'s and
**Yamaha**'s data sheets and manuals, and others. **One small part is ported:** the YM2413 FM chip's
built-in melodic instruments are **Mitsutaka Okazaki**'s estimates, from his emu2413 (MIT). [The
credits](../ATTRIBUTION.md) say what each did, and [how it was made](how-it-was-made.md) says how.

## What we added

- **No BIOS is needed.** msemu starts a game itself, as a Japanese Master System or a first Game Gear
  does, and leaves what the documents say a game finds ([starting without a BIOS](hw/boot.md)).
- **Its chips are exact to each cycle of the Z80 and each dot of the picture,** and still run late and
  in batches, with tests that the result is the same. The Z80 passes ZEXDOC and ZEXALL with every CRC
  that a Master System gives, and FluBBa's VDP Test shows "Ok." on all but four rows, where it and the
  documents disagree ([architecture](architecture.md), [the video chip](hw/vdp.md#testing-on-the-whole-machine)).
- **The Light Phaser, both paddles and the 3-D glasses.** The phaser sees the picture as the beam draws
  it, the paddle that games outside Japan look for is there beside the one sold in Japan, and a game
  for the glasses can be shown to one eye as a steady picture ([the controllers](hw/controllers.md)).
- **The Game Gear in both of its modes,** with its screen's shrinking of a Master System picture as
  documented ([the Game Gear](hw/game-gear.md)).
- **The FM chip from measurements of a real one,** andete's, for the Japanese Master System's music
  ([the FM chip](hw/fm.md)). Its rhythm sounds are silent for now.
- **It needs little:** on one core of a desktop computer the core alone ran from 31 to 60 times as fast
  as the console, in 5,000 frames of seven cartridges. The app in use is not measured yet
  ([performance](performance.md)).
