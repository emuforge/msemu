# Master System and Game Gear games

msemu plays games for Sega's Master System, Mark III and Game Gear. It is being written:
[Status](status.md) says what works.

## Where it comes from

msemu is **our own implementation, written from public documentation and tests**, and not a port of
another emulator. It rests on the research of **Charles MacDonald**, **SMS Power!** and its
contributors, **FluBBa**, **andete**, **Texas Instruments**', **Zilog**'s and **Yamaha**'s data sheets
and manuals, and others. **One small part is ported:** the YM2413 FM chip's built-in melodic
instruments are **Mitsutaka Okazaki**'s estimates, from his emu2413 (MIT). [The credits](../ATTRIBUTION.md)
say what each did.

## What we added

- **No BIOS** is needed: games start as on a Japanese Master System.
- **Its chips are crates of their own,** exact to each bus cycle, and drawn and played lazily to the
  exact dot and sample. The Z80 and the sound chip are shared with sgemu.
- **The Game Gear's Master System mode,** with its screen's scaling as documented.
