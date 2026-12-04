# The video chip

The Mark III, the Master System and the Game Gear draw their picture with a video display processor
(the VDP) that Sega made from Texas Instruments' TMS9918A. There are three of them:

- **315-5124**, in the Mark III and the first Master System.
- **315-5246**, in the Master System II. It can also draw pictures of 224 and 240 lines, and it has
  lost the 315-5124's mask bits.
- **315-5378**, in the Game Gear: a 315-5246 with 12-bit colours and a 160 x 144 screen.

Each has 16 KB of video memory, 32 colours of colour RAM, eleven registers, a status byte, and V and
H counters. The Z80 reaches them through two ports. Each also has the sound chip inside, which is
`forge-sn76489` in msemu. The crate `chip-sms-vdp` emulates the three, and knows no console.

## Where the facts are from

- **Charles MacDonald's "Sega Master System VDP documentation"** (2002), on SMS Power!'s Development
  documents page: the ports, the registers of each chip, the modes, tiles, sprites, the counters,
  the interrupts, and the Game Gear. It is the main source. MacDonald asks to be credited, and that
  his documents are not copied elsewhere or linked directly.
- **FluBBa's "SMS VDP Test"** (v1.31, 2009), a test program for the Master System. Its readme gives
  measured times within a line: when the interrupts go out, when the V counter changes, when the
  flags can be read, and when the X scroll is taken.
- **SMS Power!'s development wiki**: the pages "VDP Registers", "Sprites", "Palette", "Scanline
  Counter", "Tilemap", "Tilemap Mirroring", "Tiles", "GG VDP" and "Game Gear LCD". They name no
  authors.
- **The forum topic "Game Gear SMS mode video scaling"** on SMS Power!, by Maxim, benryves, enik and
  ccovell: how the Game Gear shrinks a Master System picture.
- **forge's `forge-tms9918`**, our own TMS9918A, for the TMS9918A's modes, which these chips still
  have. Its sources are in sgemu's `docs/hw/vdp.md`.

No other emulator's code was read, and Sega's own manuals were not opened. The crate's `README.md`
lists what it rests on, and each rule in its code names its source or says "guess".

## Time

The VDP runs at the master clock over 5: 10.738635 MHz on NTSC and 10.640685 MHz on PAL. A dot is
two of its clocks, a line 342 dots (684 clocks), and the Z80 runs one cycle per three clocks, 228 in
a line. A frame has 262 lines on NTSC and 313 on PAL, whatever the height of the picture.

In msemu a line begins where the V counter changes. FluBBa's readme gives the H counter as half of
the dot's place, counted from the picture's first dot, and the H counter of each event. From those,
a line looks like this:

| Dot | H counter | What happens |
|---|---|---|
| 0 | $F4 | the V counter changes |
| 1 | $F5 | the frame flag and the overflow flag can be read from here |
| 23 to 278 | $00 to $7F | the 256 dots of the picture |
| 35 to 290 | $06 to $85 | a collision of the picture's dots 0 to 255 can be read, 12 dots after it is drawn |
| 291 | $86 | the sprites of the next line are looked up (a guess) |
| 318, 319 | $93, $E9 | the H counter jumps |
| 339 | $F3 | the frame interrupt goes out; the X scroll of the next line is taken |
| 340 | $F3 | the line counter counts, and the line interrupt goes out |

The readme gives the events in "HClock" numbers (-18, -17, -16 and -15) that only fit its own H
counter values when they are read as Z80 cycles. That reading is ours.

The H counter has 9 bits and the top 8 are read (MacDonald, section 11), so each value lasts two
dots: $00 to $93, then $E9 to $FF, as the TMS9918A's counter does. The readme's HClock range, -47 to
294, would give $93 and $E8 one dot each; the VDP Test's "HCounter correct" fails with that and
passes with this.

## Ports

- **Control writes come in pairs.** The first byte is the address's low 8 bits, set at once. The
  second byte's low 6 bits are the address's high bits, and its top 2 bits the code: 0 reads the
  byte at the address into the read buffer and counts the address up, 1 makes data writes go to
  video memory, 2 writes the first byte to register `second & 15` (11 to 15 do nothing), and 3
  makes data writes go to colour RAM. A register write sets the address too.
- **A status read, a data read or a data write** starts the pair again.
- **There is one address,** for reading and writing, and for both memories. It counts up after each
  data access, and goes from $3FFF to 0.
- **Data reads are buffered.** A read gives the buffer, then the VDP reads the byte at the address
  into it. A data write also puts its byte in the buffer.
- **Colour RAM** on the Master System is 32 bytes `--BBGGRR`, at the address's low 5 bits. On the
  Game Gear in its own mode it is 32 words `----BBBBGGGGRRRR`: a write to an even address goes to a
  latch, and a write to an odd address writes the latch and the new byte as one colour.
- **The status byte**: bit 7 the frame flag, bit 6 too many sprites on a line, bit 5 a sprite
  collision. A read clears them and the line interrupt. Its low bits are not set by the chip.
- **The V counter** counts the lines, and jumps back once a frame so that it fits in 8 bits. The
  jumps depend on the standard and the height:

  | | 192 lines | 224 lines | 240 lines |
  |---|---|---|---|
  | NTSC | $00-$DA, $D5-$FF | $00-$EA, $E5-$FF | $00-$FF, $00-$06 (no good picture) |
  | PAL | $00-$F2, $BA-$FF | $00-$FF, $00-$02, $CA-$FF | $00-$FF, $00-$0A, $D2-$FF |

- **The H counter** does not run for the Z80: it holds the value that it had when it was last
  latched: when a Light Phaser's sensor pulled TH low, or when a write to port $3F took a TH line from
  low to high.

## Interrupts

- **The frame interrupt** goes out at the end of the first line after the picture (line 192, 224 or
  240), and the frame flag can be read about 3 Z80 cycles later, just after the V counter becomes
  $C1 (or $E1, $F1). Register 1's bit 5 lets it reach `/INT`, and acts at once while the flag is set.
- **The line interrupt** comes from a counter. MacDonald says that it counts down "on lines 0-191
  and 192" and is loaded from register 10 "on lines 193-261", and that the frame interrupt comes
  "on line $C1". As the frame interrupt comes at $F3 just before the V counter becomes $C1, an
  event at $F3 belongs to the line that comes next. So the counter counts at the end of the line
  before each of lines 0 to 192, and is loaded at the end of the others; when it passes 0 it is
  loaded again and the line interrupt is pending. With register 10 = N the interrupt comes at the
  end of lines N - 1, 2N and so on, and a handler reads the V counter as N, which is what the VDP
  Test's "Line IRQ VCount" wants (it fails with the count a line later). Register 0's bit 4 lets it
  reach `/INT`.

## Modes

Register 0's bit 2 (M4) chooses Sega's mode 4. Without it the chip has the TMS9918A's modes.

- **315-5124**: with M4 it shows mode 4 at 192 lines, or MacDonald's "invalid text mode" when
  register 1's bit 4 is set.
- **315-5246 and Game Gear**: with M4 and register 0's bit 1, register 1's bit 4 alone gives 224
  lines and bit 3 alone 240; both, or neither, 192. Bit 4 without register 0's bit 1 gives the
  invalid text mode.

### Mode 4

- **Tiles** are 8 x 8 dots of 16 colours, 32 bytes each: four bit planes a row.
- **The name table** has a 16-bit entry for each tile: the tile (9 bits), horizontal and vertical
  flip, which palette (the background's or the sprites'), and priority over sprites. With 192 lines
  it is 32 x 28 entries at register 2's bits 3 to 1 times $800; with 224 or 240 lines it is 32 x 32
  at register 2's bits 3 and 2 times $1000, plus $700.
- **Scrolling.** Register 8's top five bits count columns back from 32, and its low three move the
  picture right; the dots left of the first column are the backdrop. Register 9 moves the picture
  up, and goes round at 224 lines with a 192-line picture. Register 0's bit 6 keeps lines 0 to 15
  from scrolling sideways, and bit 7 keeps columns 24 to 31 from scrolling up and down. The X scroll
  is taken at the end of the line before; the Y scroll once, before the picture.
- **Register 0's bit 5** covers the first 8 dots with the backdrop. Register 7 is the backdrop's
  colour, from the sprites' palette.
- **Sprites.** 64, each with a vertical position in the table's first 64 bytes and a horizontal
  position and tile in pairs from byte $80. A sprite shows from the line after its vertical
  position. At most 8 show on a line; a ninth sets the overflow flag. A position of $D0 ends the list,
  in 192-line mode only. Register 1's bit 1 makes them 8 x 16 (two tiles), its bit 0 doubles their
  dots, and register 0's bit 3 moves them 8 dots left. They do not go round at the sides. The first
  in the table shows over the others, and two dots of sprites on one place set the collision flag,
  12 dots after that dot is drawn: the VDP Test's readme says of "Spr col correct HC" that
  "colliding pixels at xpos 0x83 gives a HCount of (second) 0x47", dot 166, and x = $83 is drawn at
  dot 154. 11 dots would pass the test too. A tile with priority hides sprites except where its colour is 0.
- **The 315-5124's quirks.** Some unused register bits are ANDed with the addresses that the chip
  makes: register 2's bit 0 with the name table's row (the lower rows repeat the upper ones when it
  is clear), register 3 and register 4's low bits with the tile addresses, register 5's bit 0 with
  the sprites' pairs, and register 6's low bits with the sprite tiles. With zoom, only the first
  N - 4 of N sprites on a line are doubled across; all are doubled down.

### The TMS9918A's modes

Graphics I and II, multicolour, text and the undocumented mixes work as on the TMS9918A, with its
32 sprites, four on a line. The 315-5124 still has the TMS9918A's Graphics II masks; the 315-5246
and the Game Gear do not. Register 0's bit 3 moves these sprites 8 dots left too. The Master Systems
show fixed colours of their own for TI's 16 (SMS Power!'s "Palette" page lists them). The Game Gear
shows colour RAM's colours 16 to 31 instead.

## The Game Gear

The Game Gear's cartridge decides whether it runs in its own mode or the Master System's; the
machine tells the crate with `Vdp::set_sms_mode`.

- **In its own mode** the screen shows the 160 x 144 dots in the middle of the 256 x 192 picture:
  columns 48 to 207 and rows 24 to 167, whatever the height. Colours are 12-bit.
- **In the Master System's mode** colours are the Master System's, and the VDP shrinks the picture.
  Across, it drops the first and last 8 columns and makes two of the screen's dots from three, by
  the screen's red, green and blue stripes. Down, it makes two rows from three: a 192-line picture
  has 8 rows of the backdrop above and below, and a 224-line one loses 4 rows at the top and bottom.

## What msemu does not know

- **Where the reads are in a line.** No document says when the chip reads the name table and the
  tiles, or when it looks up sprites. msemu reads each column 8 dots before it shows, and looks up
  sprites after the picture's last dot. A write in the middle of a line is seen from the next column
  read after it. The X scroll's latch, the interrupts and the flags are measured (FluBBa).
- **The Y scroll's latch** within the line, and the sprite registers' sampling, are guesses.
- **Lost writes.** MacDonald found colour writes lost on a 315-5246 when made too fast during the
  picture. msemu loses none, as no document says when.
- **The dots left of the first column** with a fine scroll sometimes show sprite 0's tile, which is
  not done.
- **How the Game Gear mixes three rows into two** in the Master System's mode. Those who looked at
  the screen saw light spread over two or three rows, and their weights do not fit every picture.
  msemu mixes by how much of each row falls in each screen row (two thirds and one third). The
  240-line picture is cropped as the 224-line one; on the Game Gear it stops the screen.
- **The invalid text mode** is drawn as TI's text mode with colours from colour RAM. MacDonald says
  each tile shows four times and that scrolling moves it within its cell; that is not done.
- **The status byte's low bits,** which are "garbage" on the Master Systems: msemu gives the
  TMS9918A's fifth sprite number, which TI's modes set.
- **Overflow and collision in the border.** FluBBa's test found that sprites in the border still
  collide and do not overflow. msemu looks sprites up on every line by the V counter, flags overflow
  only on the picture's lines, and flags collisions on all of them.
- **Why the collision flag lags.** The VDP Test puts the flag at H counter $47 for a collision at
  x = $83; its readme also says that the flag "is set at the pixel it occurs". Both hold if the
  picture starts 12 dots later against the H counter than MacDonald's table (measured on a Genesis)
  has it. msemu keeps the picture where the table has it and delays the flag; nothing that was run
  tells the two apart.
- **Four timing rows of the VDP Test** fail (below). In each the documents and the test disagree,
  so msemu follows the documents.
- **The power-on state** of registers, memories and counters: zeros.
- **A change of height in the middle of a frame:** the V counter follows the new height from that
  line on.
- **The Master System's DAC levels,** such as the 315-5124's brighter first blue: the picture gives
  each two-bit level as 0, 5, 10 or 15, and turning them into RGB is the machine's part.

## Testing on the whole machine

FluBBa's `VDPTEST.sms` checks most of the above on a Master System. It needs a Z80 that passes
ZEXDOC and exactly 228 cycles a line, so it runs on msemu as a game, not inside the crate. It is
kept, not committed, in `vdptest/1.31/` of the folder that `SEGA8_TESTS` names (the crate's
`README.md` has its hashes). `crates/msemu-core/tests/vdptest.rs` drives its "SMS VDP Test" with
the pad on the Master System, the Master System II and the Japanese one on NTSC, and the first two
on PAL, and reads
every row of its three result pages from the picture. On the Game Gear, whose screen shrinks the
picture, the pages were looked at by eye and show the same.

- **The data page** (19 rows): all "Ok." on every console.
- **The misc page** (16 rows) and **the sprite page** (20 rows): all "Ok." but these four.
  - "VINT flag HCount" and "Spr ovr correct HC": they pass when the frame and overflow flags can be
    read one Z80 cycle earlier, in the same cycle as the V counter's change. The readme puts them
    one cycle after it ($F5 against $F4), as msemu does.
  - "Frame IRQ HCount" and "Line IRQ HCount": the interrupts are where the readme puts them ($F3).
    No place of the frame interrupt from 15 dots earlier to 2 later makes the first pass, nor does
    moving the Z80's clock against the VDP's by one or two of the VDP's clocks. The second passes
    with the line interrupt at dot 2 of the next line ($F5), 4 dots later than the readme says, and
    at no other place from dot 330 to dot 10 of the next line. What they measure is not known
    without the test's source, which is not read.
- **The H counter's latch.** msemu latches it when port $3F takes a TH line from low to high, as the
  readme says ("Setting the TH pin to 0 and then 1 will latch"). "HC change on TH 0->1", "VCounter
  chg time", "HCounter mirrors", "Spr col correct HC" and the X scroll page all pass with that, and
  fail when it latches on the fall. A Light Phaser's sensor latches it when TH falls
  ([controllers](controllers.md#the-light-phaser)).
- **The X scroll page** ("Column should be straight") shows one checked column at x = 16 to 23, straight
  from top to bottom. The readme speaks of a second column for the name table; this page shows none.
- **"HCount timing & more"** shows the H counter of the frame interrupt's handler as $7E ("should
  be between $7D & $80") and of the line interrupt's as $81 ("between $83 & $86").
- **"Register Startup Values"** shows SP, AF, BC, DE, HL, IX, IY and the second set as $FFFF, IR as
  $0009, IFF2 as 0, the V counter as 0 and the H counter as $5F, from msemu's start without a BIOS
  (`boot.md`); the program gives no values to compare them with.
