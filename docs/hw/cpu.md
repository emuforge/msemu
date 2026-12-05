# The Z80 and what it sees

Every one of these consoles has a Zilog Z80 as its only processor. It runs the cartridge's program,
and reaches everything else through its memory and its ports. msemu uses forge's
[`forge-z80`](https://github.com/emuforge/forge/blob/main/crates/forge-z80/README.md), which sgemu
uses too. **The chip itself** (its registers, its cycles, interrupts, `HALT` and the undocumented
parts) is described in [sgemu's page on the Z80](https://github.com/emuforge/sgemu/blob/main/docs/hw/z80.md).
This page is about what the Z80 finds around it on the Master System, the Mark III and the Game
Gear. In the code, that is `crates/msemu-core/src/bus.rs`.

## Where the facts are from

- **Charles MacDonald's Master System technical notes** (on SMS Power!'s Development documents page):
  the memory map, the ports, and what the BIOS leaves at $C000.
- **SMS Power!'s development wiki:** "Mappers", "I/O port map", "Port3E", "Peripheral Ports",
  "Audio Control Port", "Pause Button", "Start Button", "Region Detection" and "Clock Rate". They name
  no authors.
- **FluBBa's "SMS VDP Test"** and **ZEXDOC and ZEXALL for the Master System**, run on the whole machine
  ([Development](../development.md#test-programs)).

Sega's own manuals were not opened, and no other emulator's code was read.

## The clock

The Z80 runs at the master clock over 15: 3.579545 MHz on NTSC and 3.546895 MHz on PAL (SMS Power!'s
"Clock Rate"). That is 228 Z80 cycles in each line of the picture, and 59,736 in an NTSC frame of 262
lines. Nothing on these consoles adds waits: Sega's sound chip has no READY line to the Z80
(`forge-sn76489`), and the bus answers every access in the Z80's own cycles. The Game Gear runs at the
same clock as an NTSC Master System.

## Memory

| Address | What is there |
|---|---|
| $0000-$03FF | The cartridge: always its first 1 KB on a board with Sega's mapper, so that the Z80's vectors stay |
| $0000-$BFFF | The cartridge, in three slots of 16 KB, through its mapper ([cartridges](cartridges.md)) |
| $C000-$DFFF | 8 KB of RAM |
| $E000-$FFFF | The same RAM again |
| $FFF8-$FFFB | RAM; a write here also drives the 3-D glasses ([controllers](controllers.md#the-3-d-glasses)) |
| $FFFC-$FFFF | RAM; a write here also goes to Sega's mapper ("Mappers") |

**The mapper's registers are written through the RAM.** A write from $FFFC to $FFFF goes to the RAM,
and the cartridge sees it too. A read gives the RAM's byte, which is what was written last.

**Port $3E turns parts of the memory on and off,** each bit low for on ("Port3E"): bit 7 the
expansion slot, bit 6 the cartridge slot, bit 5 the card slot, bit 4 the RAM, bit 3 the BIOS and
bit 2 the I/O chip. msemu has only the cartridge slot and the RAM behind it. With bit 6 high, the
cartridge reads $FF; with bit 4 high, the RAM does. The expansion and card slots and the BIOS are
never there. A game starts with $AB, the cartridge, the RAM and the I/O chip on ([starting without a
BIOS](boot.md)). On a Game Gear in its own mode, the cartridge and the RAM are always on, whatever port
$3E says (its BIOS, which would need the port, is never used).

Writes reach the cartridge and the RAM whatever port $3E says (a guess: no document that was read says
what a write to a part that is off does).

## Ports

**The ports are told apart by three address lines,** A7, A6 and A0 ("I/O port map", "Peripheral
Ports"). So each port is seen again in many places: $BE, $BC and $80 are all the VDP's data port. The
usual names are the ones in the table.

| A7 | A6 | A0 | Port | Read | Write |
|---|---|---|---|---|---|
| 0 | 0 | 0 | $3E | $FF | memory control (above) |
| 0 | 0 | 1 | $3F | $FF | I/O control: the TR and TH lines of both controller ports ([controllers](controllers.md#how-the-console-reads-them)) |
| 0 | 1 | 0 | $7E | the V counter | the sound chip |
| 0 | 1 | 1 | $7F | the H counter | the sound chip |
| 1 | 0 | 0 | $BE | the VDP's data | the VDP's data |
| 1 | 0 | 1 | $BF | the VDP's status | the VDP's control |
| 1 | 1 | 0 | $DC | controller port A, and B's up and down | nothing |
| 1 | 1 | 1 | $DD | the rest of port B, the reset button and both TH lines | nothing |

- **With the I/O chip off** (port $3E bit 2 high), $DC and $DD read $FF. $F2 then reads $FE on a Master
  System outside Japan, which has no FM unit: "Audio Control Port" gives %10 in its two low bits there,
  and the other bits are a guess.
- **The Mark III has no port $3F** ("Peripheral Ports": its TH pins are ground), so writes there do
  nothing on it.
- **The Game Gear in its own mode has no port $3E:** writes to it do nothing.
- **The FM unit** of the Japanese Master System and the Mark III is decoded more fully: $F0 is the
  YM2413's address, $F1 its data and $F2 the audio control ([sound](sound.md)). A read of $F2 with the
  I/O chip off gives back the two bits that were written there; that is how games find the FM unit
  ("Audio Control Port"). With the I/O chip on, $F2 reads as $DC, as on every console.
- **What nothing answers** reads $FF (a guess: SMS Power!'s "I/O port map" gives the open bus on the
  first Master System and $FF on the second).
- **The Game Gear in its own mode** has ports $00 to $06 first, and its pads only at $C0, $C1, $DC and
  $DD ([the Game Gear](game-gear.md#its-ports)).

## Interrupts

The VDP's `/INT` output is the Z80's `/INT`. It is low while the frame interrupt or the line interrupt
is pending and allowed ([the video chip](vdp.md#interrupts)), and it stays low until the program reads
the VDP's status. Nothing drives the data bus in an interrupt acknowledge, so the Z80 reads $FF: in IM 0
that is `RST $38`, IM 1 calls $0038 anyway, and in IM 2 the low byte of the table's address is $FF.

**The pause button is `/NMI`** ("Pause Button"). A press is an edge, and the Z80 goes to $0066 once for
each press, however long it is held. msemu reads the buttons once a frame, so a press reaches `/NMI` at
the start of the frame's run, at the start of V-blank. The Game Gear's Start button is the pause button
only in the Master System's mode; in its own mode it is a bit of port $00, and there is no NMI.

## An example: the frame interrupt

How a game that waits in `HALT` for the next frame gets there, step by step:

1. **The Z80 halts.** It runs no program, only NOPs. msemu asks the VDP for the first cycle at which
   `/INT` could go low, and moves the Z80's time and its R register on to it in one step. A test in
   `forge-z80` runs a halted Z80 both ways, NOP by NOP and in one step, and checks that they end the same.
2. **The VDP is caught up.** At the last cycle of an instruction, and of the step above, the Z80 asks
   for `/INT`, from the cycle that the VDP gave on (before it, the line is high, and nothing is asked).
   The bus first runs the VDP to that cycle (three of its input clocks for each Z80 cycle), drawing the
   lines in between.
3. **The frame interrupt goes out** at the end of the first line after the picture (line 192 of a
   192-line picture), at H counter $F3, just before the V counter becomes $C1. If register 1's bit 5 is
   set, `/INT` is low.
4. **The Z80 takes it** if its interrupts are on: the acknowledge reads $FF, and in IM 1 it calls $0038,
   13 cycles in all.
5. **The handler reads port $BF.** The bus catches the VDP up to that very cycle and gives the status:
   bit 7 set for the frame. The read clears the flags, and `/INT` goes high.

A read of the V counter at $7E, or a write to the VDP, goes the same way: the chip that is reached is
caught up to the cycle of the access, and nothing else is. Why that gives the same result as running
every chip at every cycle is in [the architecture](../architecture.md#time).

## What is not here

- **The expansion and card slots, and the BIOS.** Port $3E can turn them on, and then nothing is there.
- **The counter in port $F2's bits 7 to 5,** which Charles MacDonald describes on the SMS Power!
  forums: those bits read 0 here.
- **What a read of a port that nothing drives** really gives on each console (above: $FF).
