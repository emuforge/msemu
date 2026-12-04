# Architecture

How msemu is put together, and how its parts run and talk to each other.

## The parts

| Crate | What it is |
|---|---|
| `chip-z80` | The Zilog Z80, exact to each bus cycle (sgemu's, in its repository). |
| `chip-sn76489` | The SN76489 sound chip, here Sega's kind inside the VDP (sgemu's). |
| `chip-sms-vdp` | Sega's VDPs: the 315-5124, 315-5246 and the Game Gear's 315-5378, drawn lazily to the exact dot. |
| `chip-ym2413` | Yamaha's YM2413 FM chip, made in batches. Its built-in instruments come from outside. |
| `opll-patches` | The YM2413's built-in instruments: the part that is ported, from emu2413 (`ATTRIBUTION.md`). |
| `msemu-core` | The consoles: the bus, the cartridges and their mappers, the controllers, the start without a BIOS, and the frame. |

## Time

The master clock is 53.693175 MHz on NTSC and 53.203424 MHz on PAL. The Z80, the sound chips and the
FM chip run at a fifteenth of it, and the VDP's dots at a tenth:

| | VDP input clocks | |
|---|---|---|
| Z80 cycle | 3 | 3.579545 MHz on NTSC |
| Dot | 2 | 342 in a line |
| Line | 684 | 228 Z80 cycles |
| Sound sample | 240 | the PSG's, 80 Z80 cycles |
| FM sample | 216 | 72 Z80 cycles |
| Frame | 684 × 262 (NTSC), × 313 (PAL) | 59.92 and 49.70 a second |

**The Z80 leads.** It runs whole instructions until the frame's end. Every access names its own
cycle, and the bus catches up the chip that it reaches to that cycle before it answers. The VDP and
the sound chips run late, and nothing can see that.

## How they talk

- **Memory:** the cartridge's three slots from $0000 to $BFFF through its mapper, and 8 KB of RAM at
  $C000, seen again at $E000. Sega's mapper is written at $FFFC to $FFFF, which is RAM too.
- **Ports,** told apart by A7, A6 and A0: $3E and $3F (memory and I/O control), $7E and $7F (the V
  and H counters, and the sound chip), $BE and $BF (the VDP), $DC and $DD (the pads), $F0 to $F2 (the
  FM chip). The Game Gear also has $00 to $06 in its own mode.
- **Interrupts:** the VDP's `/INT` is the Z80's; the pause button is `/NMI`.

## Pictures, sound and savestates

A frame ends at the start of V-blank. The core gives the picture as colours of four bits each, the
sound of both chips as 16-bit stereo at the PSG's rate, and its whole state through forge's
`forge-state`.
