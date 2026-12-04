# chip-sms-vdp

Sega's video display processors: the 315-5124 of the Mark III and the first Master System, the
315-5246 of the Master System II, and the 315-5378 of the Game Gear. They are drawn lazily and
exact to the dot. The crate knows no console: msemu uses it, and it can move to forge as it is. It
is our own implementation, written from public documents, under MPL-2.0. How the chips work, as
this crate needs them, is in [`docs/hw/vdp.md`](../../docs/hw/vdp.md).

## What it rests on

| Source | Author | Link | Terms | Used for |
|---|---|---|---|---|
| Sega Master System VDP documentation (2002-11-12) | Charles MacDonald | SMS Power!'s Development documents page, <https://www.smspower.org/Development/Documents> (he asks to be credited, and that his documents are not re-hosted or linked directly) | facts taken, no text or table copied | the ports and the control pair, the code register, the read buffer, the status flags, colour RAM and the Game Gear's latch, the modes of each chip, the registers and the 315-5124's mask bits, tiles, the background and its scroll and locks, sprites and their look-up, the 315-5124's zoom, the V counter of each height and standard, the H counter's runs, the frame and line interrupts and the line counter, the Game Gear's window and its Master System mode |
| SMS VDP Test v1.31 (2009), its readme | FluBBa | <https://www.smspower.org/Homebrew/SMSVDPTest-SMS> | no licence stated; facts taken from the readme | the H counter as a function of the dot, the dots of the frame and line interrupts, the V counter's change, the frame and overflow flags, the X scroll's latch; the collision flag's dot (its test "Spr col correct HC"); the H counter's runs ("HCounter correct") and the line interrupt's line ("Line IRQ VCount") as the program finds them on msemu; what the flags do with the display off, off the screen and in the border; the ports' small rules (one address, the buffer filled by writes, registers 11 to 15) |
| SMS Power! development wiki: "VDP Registers", "Sprites", "Palette", "Scanline Counter", "Tilemap", "Tilemap Mirroring", "Tiles", "GG VDP", "Game Gear LCD" | SMS Power! (no authors named) | <https://www.smspower.org/Development/Index> | no licence stated; facts taken | the 315-5124's mask bits as address bits (registers 2 to 6), the zoom of the first N - 4 sprites on the 315-5124, the fixed colours of TI's modes on the Master System, the Game Gear's latch and its colours in TI's modes, the Y scroll read once a frame, the Game Gear's shrinking of the Master System's picture |
| Forum topic "Game Gear SMS mode video scaling" (2007 to 2016) | Maxim, benryves, enik, ccovell | <https://www.smspower.org/forums/9562> | forum posts; facts taken | the Game Gear's colour stripes, the 8 blank rows of a 192-line picture, the 4 rows lost from a 224-line one, and what is not known about mixing rows |
| forge's `forge-tms9918` (written for sgemu) and its sources (TI's TMS9918A data manual, Karl Guttag's documents, Sean Young's description) | emuforge | forge's `crates/forge-tms9918` | ours, MPL-2.0 | TI's modes (their tables, Graphics II's masks, multicolour, text, the undocumented modes), TI's sprites and the fifth sprite flag; the horizontal counter's runs (Sergio Maggi's diagram, which it cites); the way of drawing late and of testing it |

## What it does not use

No other emulator's source, of these consoles or of a Sega VDP or TMS9918 in any language or form,
HDL too. No leaked documents: SMS Power!'s "Official SMS/GG documentation" was not opened, and the
wiki's notes that quote Sega's documents ("according to Sega's official documentation") are not
used. No console ROM, BIOS or disassembly. The VDP Test's assembly source (`testmain.asm`) was not
read, only its readme. MacDonald's "SMS/GG hardware notes" were not needed.

The VDP Test is fetched for local runs only and not committed (it has no licence): it is in
`vdptest/1.31/` of the folder that `SEGA8_TESTS` names, from `SMSVDPTest-SMS-1.31.zip` (SHA-256
`6b8f113e54c084d542ae2f87951451724b4dfa85eae95f3b9a5121e6b1bd1179`; `VDPTEST.sms`
`2b64b55ded7406aecf60a85547639dd4a0ab9f9c212a04676b79e15e8711f3a0`). It needs a whole machine
(a Z80 and the I/O chip that latches the H counter), so it cannot run in this crate. On msemu it is
run as a game, and it shows its results on the screen (some of its columns are for the eye only,
its readme says). `crates/msemu-core/tests/vdptest.rs` reads every result row from the picture on
each Master System, NTSC and PAL; `docs/hw/vdp.md`, "Testing on the whole machine", says what
passes and what does not, and why.
The copies of the wiki pages that were read are in `smspower-wiki/` beside it.

## Tests

```sh
cargo test -p chip-sms-vdp
```

- `tests/ports.rs`: the control pair, the address and code, the read buffer, registers and colour
  RAM, the Game Gear's latch and its Master System mode.
- `tests/mode4.rs`: tiles, attributes, scroll and its locks and latches, the left column, the
  taller pictures, the 315-5124's mask bits, writes in the middle of a line, and the picture being
  drawn (`Vdp::drawing`) on either side of the beam.
- `tests/sprites.rs`: where sprites show, eight on a line, the end of the list, sizes, zoom on each
  chip, the early clock, overflow and collision to the clock (the collision 12 dots after it is
  drawn), the 315-5124's mask bits.
- `tests/legacy.rs`: TI's modes and their colours on each chip, Graphics II's masks, text mode, TI's
  sprites.
- `tests/gamegear.rs`: the Game Gear's window, and its shrunk picture in the Master System's mode.
- `tests/timing.rs`: frame lengths, the V counter of each height and standard, the H counter (two
  dots for each value), the frame and line interrupts (the line interrupt at the end of line N - 1)
  and the frame flag to the clock, and drawing late against drawing dot by
  dot over random accesses for each chip and standard (reads, `/INT`, pictures and the saved state).
- `tests/state.rs`: savestates in the middle of a line and at a frame's end, their layout, and
  refusing another chip's or a damaged one.
