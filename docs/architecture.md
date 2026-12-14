# Architecture

How msemu is put together, and how its parts run and talk to each other.

## The parts

| Crate | What it is |
|---|---|
| `forge-z80` | The Zilog Z80, exact to each bus cycle (forge's). |
| `forge-sn76489` | The SN76489 sound chip, here Sega's kind inside the VDP (forge's). |
| `chip-sms-vdp` | Sega's VDPs: the 315-5124, 315-5246 and the Game Gear's 315-5378, drawn lazily to the exact dot. |
| `forge-ym2413` | Yamaha's YM2413 FM chip, made in batches. Its built-in instruments come from outside (forge's). |
| `forge-opll-patches` | The YM2413's built-in instruments: the part that is ported, from emu2413 (`ATTRIBUTION.md`; forge's). |
| `msemu-core` | The consoles: the bus, the cartridges and their mappers, the controllers, the start without a BIOS, the frame and the mix. |

The chip crates know no console; `msemu-core` joins them. The apps are around it:

| App | What it is |
|---|---|
| `apps/msemu` | The app: forge's `forge-app`, with what msemu says of its consoles and default-built optional extras. Standalone, `--control`, `--core`, and the `CORE` struct that front ends load. |
| `apps/msemu-libretro` | The loadable native core: dual-exports libretro (`retro_*`) via `forge-libretro` and the emuforge C API (`emuforge_*` v0.2) via `forge-c`, with embedded icon and controller layout assets. |
| `apps/msemu-wasm` | The WebAssembly core: forge's `forge-wasm` zero-import adapter over `msemu::CORE`. |
| `apps/msemu-dev` | Runs the core without a window, to time it, take pictures, and compare builds ([Development](development.md)). |
| `apps/msemu-lab` | The compatibility lab, on forge's `forge-sweep`. |

## Time

The master clock is 53.693175 MHz on NTSC and 53.203424 MHz on PAL. The Z80, the PSG and the FM chip run
at a fifteenth of it (3.579545 and 3.546895 MHz), and the VDP at a fifth, with a dot every two of its
clocks:

| | VDP input clocks | |
|---|---|---|
| Z80 cycle | 3 | 3.579545 MHz on NTSC |
| Dot | 2 | 342 in a line |
| Line | 684 | 228 Z80 cycles |
| PSG sample | 240 | 80 Z80 cycles: five of the chip's steps |
| FM sample | 216 | 72 Z80 cycles |
| Frame | 684 × 262 (NTSC), × 313 (PAL) | 59.92 and 49.70 a second |

**The Z80 leads.** It runs whole instructions, and every access names its own cycle. The bus first
catches up the chip that the access reaches to that cycle, and then answers. Every other part runs late:

- **The VDP** is caught up when the Z80 reaches one of its ports, when the Z80 samples `/INT`, when a
  Light Phaser's sensor has to see the picture, and at the end of the frame. The Z80 samples `/INT` only
  from the time that the VDP says it can next go low on, or after a write, a port access or an interrupt:
  before that the line is high, and the VDP is not asked.
  It draws every dot up to that time, in spans, with the same result as drawing dot by dot (a test in
  the crate compares both over random accesses).
- **The PSG and the FM chip** are caught up at each write to them, and at the end of the frame. They
  cannot be read, so nothing in the console can see how late they are.
- **The controllers** are asked for their lines at the cycle of each read of $DC or $DD. The Paddle's
  own clock is worked out from the time.

**Nothing can see that a part runs late,** because each is caught up before anything that depends on
it: a read, `/INT`, or the end of the frame. A halted Z80 does not run its NOPs one by one: it asks the
VDP for the first cycle at which `/INT` could go low, and moves to it in one step.

## A frame

`Machine::run_frame` runs one frame, and ends where a picture is finished, at the start of V-blank:

1. **The sound of the last frame is dropped,** in both chips.
2. **The buttons are set** for the whole frame. A new press of the pause button (the Game Gear's Start in
   the Master System's mode) is an edge on the Z80's `/NMI`.
3. **The Z80 runs** until the first cycle at or after the end of the picture's last line. It runs whole
   instructions, so it can end a few cycles after that; the next frame goes on from there.
4. **The Light Phasers are looked at** up to that cycle, before the aim can change.
5. **The VDP, the PSG and the FM chip are caught up** to the same cycle. The VDP's picture is finished.
6. **The sound is mixed:** the FM chip's samples onto the PSG's, as port $F2 says ([sound](hw/sound.md#the-mix)).

The core then gives the picture, the sound of the frame and, when asked, its state.

## How the parts meet

| | Where they meet | How |
|---|---|---|
| Z80 and cartridge | $0000-$BFFF, and writes to $FFFC-$FFFF | Reads through the mapper; writes to the mapper's registers or to the cartridge's RAM ([cartridges](hw/cartridges.md)) |
| Z80 and RAM | $C000-$FFFF | 8 KB, seen twice |
| Z80 and memory control | port $3E | turns the cartridge, the RAM and the I/O chip on and off ([the Z80](hw/cpu.md#memory)) |
| Z80 and VDP | ports $7E, $7F, $BE and $BF, and `/INT` | The counters, data, control and status; the frame and line interrupts ([the video chip](hw/vdp.md)) |
| Z80 and PSG | writes to $7E and $7F; on the Game Gear, $06 | ([sound](hw/sound.md#the-psg)) |
| Z80 and FM chip | $F0, $F1 and $F2 | Address, data, and what is heard ([sound](hw/sound.md#port-f2)) |
| Z80 and controllers | ports $3F, $DC and $DD | The I/O chip: the lines of both ports, the reset button, TR and TH as outputs ([controllers](hw/controllers.md)) |
| Pause button and Z80 | `/NMI` | An edge for each press |
| I/O chip and VDP | TH | A write to $3F that takes TH from low to high latches the H counter |
| Light Phaser and VDP | TH, and the picture | The sensor sees the picture as the beam draws it, and pulls TH low, which latches the H counter |
| VDP and PSG | one chip on the console | Nothing between them here: they share only the clock |
| PSG and FM chip | the mix | Port $F2 says which is heard; they are added at the end of the frame |
| Game Gear and its link port | ports $01 to $05 | Kept as written; nothing at the other end ([the Game Gear](hw/game-gear.md#the-link-port)) |

## Who holds up whom

**Nothing holds up the Z80 on these consoles.** Sega's PSG has no READY line to it, unlike Texas
Instruments' chip in the SG-1000, which holds the Z80 on each write. The YM2413 needs a program to wait
between writes, but holds nothing itself: a program that does not wait is not punished. The cartridge
port has the Z80's `/WAIT`, and no cartridge here uses it. So every access takes the Z80's own cycles,
and the bus answers each one with no wait.

## Pictures, sound and savestates

- **The picture** is the VDP's last finished one, as colours of four bits each: 256 dots wide and 192,
  224 or 240 rows on the Master Systems, and 160 x 144 on the Game Gear.
- **The sound** is both chips mixed, as 16-bit stereo at the PSG's rate: 44,744 samples a second on
  NTSC.
- **Savestates** have the whole console, through forge's `forge-state`: root section `MSCO` (v1)
  wrapping `Z80 ` (v1) and `MSBS` (v2, still reading v1), which nests `CART` (v1), `SVDP` (v1),
  `SN76` (v1), and optional `OPLL` (v1). See [Savestates](savestates.md) for the exact layout,
  file wrapper, validation, and layout-test rules.
