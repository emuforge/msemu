# Attribution

**msemu is our own implementation, written from public documentation and tests,** and not a port of
an emulator. **One small part is ported,** and named below. This code is MPL-2.0 (`COPYING`). It is
not called a clean room: AI agents wrote it with a person, and what they learned in their training
cannot be ruled out. The way it is made is in
[the harness](https://github.com/emuforge/harness/blob/main/guides/from-scratch.md).

It rests on the research of many people. They have no part in msemu: please report its problems here,
and not to them. Each chip crate's `README.md` names what that chip rests on, in more detail.

## Not used

- The source of any other emulator of these consoles, or of a Z80, Sega VDP, TMS9918, SN76489 or
  YM2413 inside one, in any language, HDL too, but for the part that is ported below.
- The console maker's manuals and development kits, which are confidential, and documents of unstated
  origin that look like them.
- The console maker's BIOS ROMs, and disassemblies of them. msemu starts games without one.
- The YM2413's instrument ROM, read from a die.
- Lists of boards for each game from other emulators. The table of mappers is our own.

## What is ported

**The YM2413's 15 built-in melodic instruments and 3 rhythm instruments** (forge's `forge-opll-patches`) are a port of
the YM2413 set in **emu2413 by Mitsutaka Okazaki** (MIT), <https://github.com/digital-sound-antiques/emu2413>,
tag 1.7.0. Its author describes these values as estimated from recordings of a real chip, and not
copied from its ROM. That is credited as his account, and we did not check it. Those who ported them
did not write the FM chip's code, and those who wrote it did not read emu2413. Its three rhythm
instruments are marked there as taken from the VRC7, a derivative of the YM2413 whose ROM was read
out of a chip and holds three drum instruments that it cannot play. That they are the YM2413's too
is a guess; the owner chose them so that the rhythm sounds are heard, rather than silence.

## Documents and measurements

- **Charles MacDonald**: his Master System, Game Gear and VDP documents (on SMS Power!). His terms ask
  for this credit, and that his documents are neither copied to another site nor linked to directly.
- **SMS Power!** and its contributors (<https://www.smspower.org/Development/Index>): the mappers, the
  ports, the pads, region detection, the FM unit's audio control, the header, the clocks.
- **FluBBa**: the measurements in his SMS VDP Test's readme.
- **Texas Instruments**, **Zilog** and **Yamaha**: data sheets and manuals.
- **andete** (openMSX): his measurements of the YM2413: its envelopes, phases, rhythm and noise.
- **Matthew Gambrell** and **Olli Niemitalo**: the formulas of the OPL chips' log-sine and exponent
  tables, as andete's notes give them.
- **Sean Young**, **Patrik Rak**, **Maxim** and the others that sgemu's credits name for the chips
  that both share.

## Test data and programs

The chip crates' `README.md` files name each, with its license and commit.

## In the app

The app is forge's ([forge-app](https://github.com/emuforge/forge)), with what it is built from:

- The menu's font is from `font8x8` by Daniel Hepper, in the public domain.
- **The `pulseaudio` crate** by Colin Marc, MIT, makes and reads the messages for PulseAudio and PipeWire,
  in forge's sound on Linux: <https://github.com/colinmarc/pulseaudio-rs>.
- The gamepad mappings that `gilrs` has are from the SDL game controller database.
- This software is based in part on the work of the Independent JPEG Group (through the
  `jpeg-encoder` crate, which writes screenshots).
- `sha1_smol` by Armin Ronacher (BSD-3-Clause) makes the SHA-1 that names a cartridge.
