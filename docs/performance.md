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
| **The VDP says when `/INT` can next go low.** A halted Z80 skips to that cycle in one step, with its time and R register moved as if it had run each NOP | The time can be too early, which costs only another look, and never too late. A test in `forge-z80` runs a halted Z80 both ways and compares them |
| **The PSG makes its sound in batches,** many steps at once where no counter reaches zero and the noise does not shift | `forge-sn76489`'s tests make the same writes in one batch, in many small ones and a step at a time, and get the same samples |
| **The FM chip makes its sound in batches** at each write and at the end of the frame | `forge-ym2413`'s tests make random writes in one batch, in many small ones and a sample at a time, and get the same sound |
| **A mapper works out where each 8 KB of $0000-$BFFF reads from** once, when a bank is written, and not at each read | A read can only see the banks as they were last written |
| **Nothing is allocated while a game runs.** The sound buffers are made once, with room for more than four frames | No result depends on it |
| **The picture is drawn for the Light Phaser only when one is plugged in** and its sensor can see | Without a sensor nothing reads the picture before the frame's end |

## Measured speed

The core alone, in a release build (`cargo build --release`) of commit `7ab6cea`, with `msemu-dev run
GAME --frames 5000 --plays`, which runs 5,000 frames with the buttons that it presses itself and prints
the frames a second. Each was run twice, in alternating rounds, on an **AMD Ryzen 9 5950X** (one core;
the machine was doing other work at the same time, with a load of about 11 on its 32 threads). Seven
cartridges in five kinds of run, NTSC unless said:

| Kind | Frames a second | Times real time |
|---|---|---|
| Master System II, Sega's mapper (two cartridges) | 3,326 to 3,602 | 56 to 60 |
| Master System II, Codemasters' mapper | 2,753 and 2,847 | 46 and 48 |
| Master System II on PAL, Sega's mapper | 3,167 and 3,180 | 64 |
| Japanese Master System with the FM chip (two cartridges) | 1,831 to 2,420 | 31 to 40 |
| Game Gear in its own mode (three cartridges) | 2,959 to 3,365 | 49 to 56 |

**What these numbers do not show.** They are the core only: no window, no picture shown, no sound
device. They are few cartridges, each for 83 seconds of the console's time, with presses that do not
play the game. The machine was not idle, and the two runs of one cartridge differ by up to a third
(1,831 and 2,420). They show that the consoles with the FM chip are the slowest, and that the core needs less
than a thirtieth of one core of this machine for real time in each kind.

## What is not measured yet

- **The app in use,** from the core to the screen: the picture shown, the sound played, the input read,
  and the time it rests between frames. Commandment 8 asks for it, and it has not been done.
- **A speed standard:** a fixed piece of work, settings and limits in this repository, run by one
  command without anybody there. There is none yet ([roadmap](../ROADMAP.md)).
- **A count of where the time goes** inside the core. No shortcut beyond those above was tried, since
  none was shown to be needed.
