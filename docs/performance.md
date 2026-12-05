# Performance

msemu is exact to the Z80's cycle and the VDP's dot, and still does little for each frame. **What it
puts out is the same as running every part at every cycle.** Each way of saving time below is taken only
where nothing in the console could see the difference, and the tests that compare both ways are named.
It is all safe Rust (`#![forbid(unsafe_code)]` in every crate of the core), with no threads and no
generated machine code, and no shortcut knows any game.

## How the core is kept cheap

| What is done | Why the result is the same |
|---|---|
| **The VDP runs late,** and draws whole spans of a line at once when something needs it: a port, `/INT`, a Light Phaser, the end of a frame | It is caught up to the exact cycle before anything can see it. `chip-sms-vdp`'s `tests/timing.rs` runs random accesses on each chip and standard both ways, late and dot by dot, and compares the reads, `/INT`, the pictures and the saved state |
| **The Z80 asks for `/INT` only when it can be low.** The VDP says when it can next go low, and the Z80 does not ask before that cycle, unless a write, a port access or an interrupt came in between. Before, each question made the VDP catch up, 3,500 to 5,700 times a frame, and each line was drawn in 15 to 20 pieces | Before that cycle the line is high, so the answer would be no. The time can be too early, which costs only another question, and never too late. A test in `forge-z80` runs a program that keeps moving its interrupt both ways, asking at every instruction and asking ahead, and compares the CPU, every access and memory |
| **A halted Z80 skips** to the cycle where `/INT` can next go low in one step, with its time and R register moved as if it had run each NOP | The same reason. A test in `forge-z80` runs a halted Z80 both ways and compares them |
| **Mode 4 draws a column's 8 dots at once.** The colour numbers of all 8 come from the four planes with one look-up each (`forge-planar`), and the sprites are looked at only where the column has any | `forge-planar`'s tests compare it with taking each bit alone, for every byte of each plane. The dots are written in the same places with the same colours |
| **The PSG makes its sound in batches,** many steps at once where no counter reaches zero and the noise does not shift | `forge-sn76489`'s tests make the same writes in one batch, in many small ones and a step at a time, and get the same samples |
| **The FM chip makes its sound in batches** at each write and at the end of the frame, and works out what its registers give each operator (instrument, key scales, phase step) once a batch, not for every sample | Registers change only between batches. `forge-ym2413`'s tests make random writes in one batch, in many small ones and a sample at a time, and get the same sound |
| **A mapper works out where each 8 KB of $0000-$BFFF reads from** once, when a bank is written, and not at each read | A read can only see the banks as they were last written |
| **Nothing is allocated while a game runs.** The sound buffers are made once, with room for more than four frames | No result depends on it |
| **The picture is drawn for the Light Phaser only when one is plugged in** and its sensor can see | Without a sensor nothing reads the picture before the frame's end |
| **The app turns colours into the screen's with a table** of all 4,096 | The same colour for each value: each four bits twice |

### How it was checked

Each change was compared with the build before it, frame by frame, with forge's `tools/builds.py`
([Development](development.md#comparing-two-builds)): the RAM, the picture, the sound and the whole
state of every frame of 3,000, with buttons pressed (`--plays`). That was 148 Master System and Mark
III cartridges (every eighth file of the No-Intro set, unlicensed ones too), 123 Game Gear cartridges
(every tenth), and seven runs on the Japanese Master System with the FM chip and on PAL. Every frame of
all of them was the same. `reload`, which loads states in the middle of runs, found no difference in
the 47 runs of the smaller lists. The core's tests and the test programs pass.

## Measured speed

### The core alone

The CPU time of a frame (`msemu-dev run GAME --frames 5000 --plays`), with commit `86b51bb`'s core
(on forge `4ec8efe`) and this one's (on forge `79785d0`), timed in turns on one CPU by forge's `builds.py
times`, the lowest of two rounds. An **AMD Ryzen 9 5950X**, on 2026-12-05, with little else running (a
load of about 1 on its 32 threads):

| Run | Before | After | Of the old time |
|---|---|---|---|
| *Sonic The Hedgehog*, Master System | 270 µs | 170 µs | 0.63 |
| *Wonder Boy III*, Master System on PAL | 327 µs | 181 µs | 0.55 |
| *Ys*, Japanese Master System with the FM chip | 406 µs | 268 µs | 0.66 |
| *Phantasy Star*, Japanese Master System with the FM chip | 418 µs | 279 µs | 0.67 |
| *Columns*, Game Gear | 285 µs | 168 µs | 0.59 |

Over the six runs of the list (the sixth is another revision of *Columns*), the core takes **0.61 of
its old time**. A frame of the console is 16.7 ms, so the core needs about one hundredth of one core
of this machine for real time; with the FM chip, about one sixtieth.

### The app in use

The whole app (all its threads, the kernel's time too) on a Wayland desktop with an Intel Arc A750,
*Sonic The Hedgehog* (Master System) from power on without buttons, at volume 0, for 21 seconds at
normal speed. The old and the new app in turns, twice, on the same day and machine:

| | Before | After |
|---|---|---|
| % of one CPU core | 4.14 and 4.14 | 3.10 and 3.19 |

What is left is mostly the app's own work for each frame, which forge-app does for every emulator:
showing the picture, the window and the sound.

**What these numbers do not show.** They are few games, on one fast machine; modest hardware was not
tried. The app was measured without sound played and on a title screen and its demo.

## What is not measured yet

- **The app in use with sound,** in play, and on modest hardware: only the measurement above was made.
- **A speed standard:** a fixed piece of work, settings and limits in this repository, run by one
  command without anybody there. There is none yet ([roadmap](../ROADMAP.md)).
- **What is left:** on 2026-12-05 the picture took about a third of a frame, the Z80 a quarter, and the
  FM chip a third of a frame where it plays. The VDP still catches up at each port access; a queue of
  writes, as `forge-tms9918` has, is the next thing to try.
