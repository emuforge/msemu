# Performance

msemu is exact to the Z80's cycle and the VDP's dot, and still does little for each frame. **What it
puts out is the same as running every part at every cycle.** Each way of saving time below is taken only
where nothing in the console could see the difference, and the tests that compare both ways are named.
It is all safe Rust (`#![forbid(unsafe_code)]` in every crate of the core), with no threads and no
generated machine code, and no shortcut knows any game.

## How the core is kept cheap

| What is done | Why the result is the same |
|---|---|
| **The VDP runs late and queues VRAM/CRAM bursts,** drawing whole spans of a line at once when something needs it: a register change, a status read, `/INT`, a Light Phaser, or the end of a frame. `write_data` appends to a 128-entry timestamped queue drained during `catch_up`, while `read_data` and non-register `write_control` accesses avoid catching up by reading the latest queued byte when needed | Every queued VRAM/CRAM write takes effect at its exact VDP clock before later dots draw, and saving state flushes the queue first. `chip-sms-vdp`'s `tests/timing.rs` runs random accesses on each chip and standard both ways, late and dot by dot, and compares reads, `/INT`, pictures, and saved state; `tests/ports.rs` verifies queue overflow, read-back, and savestate flushing |
| **The Z80 asks for `/INT` only when it can be low.** The VDP says when it can next go low, and the Z80 does not ask before that cycle, unless a write, a port access or an interrupt came in between. Before, each question made the VDP catch up, 3,500 to 5,700 times a frame, and each line was drawn in 15 to 20 pieces | Before that cycle the line is high, so the answer would be no. The time can be too early, which costs only another question, and never too late. A test in `forge-z80` runs a program that keeps moving its interrupt both ways, asking at every instruction and asking ahead, and compares the CPU, every access and memory |
| **A halted Z80 skips** to the cycle where `/INT` can next go low in one step, with its time and R register moved as if it had run each NOP | The same reason. A test in `forge-z80` runs a halted Z80 both ways and compares them |
| **Mode 4 fetches columns in a hoisted span, draws 8-dot columns with `& 0x0F` palette masks, and decodes sprites with `forge-planar::planes4`.** `fetch_mode4_range` hoists scanline invariants, replaces `% 224` with a single subtraction, and reads all four planes together; `draw_mode4` specializes full 8-dot columns with a 64-bit sprite-empty check; `look_up_sprites` tracks `sprites_dirty` to skip zeroing sprite-free lines, uses an 8-slot stack array by default (64 when `no_sprite_limit` is set), skips empty rows, and pre-clips `planes4` sprite rows | `forge-planar`'s tests compare `planes4` against bit-by-bit decoding for all plane bytes; `self.line < 192` and `sy < 224` guarantee `self.line + sy < 448`, so one subtraction matches `% 224`; `sprites_dirty` is rebuilt on savestate load and set whenever any sprite dot is recorded |
| **The PSG makes its sound in batches,** many steps at once where no counter reaches zero and the noise does not shift | `forge-sn76489`'s tests make the same writes in one batch, in many small ones and a step at a time, and get the same samples |
| **The FM chip makes its sound in batches** at each write and at the end of the frame, works out operator parameters once per batch, and `Machine::mix()` bypasses mixing completely when FM is off (returning `psg.samples()` directly) or uses incremental Bresenham stepping when FM is active | Registers change only between batches (`forge-ym2413`'s tests compare batched vs sample-by-sample); when FM is off with default volumes, `mix()` is the identity on PSG samples; `bresenham_fm_stepping_matches_exact_division_over_full_frame` and `fm_off_mix_returns_psg_samples_directly_and_resets_on_load_state` verify both paths |
| **A mapper pre-computes 8 KB window bases, pads ROM to a power of two with `$FF`, and gates the Janggun bit-reversal check** behind `has_reversed` | SHA-1 and header detection run on the unpadded bytes; padding with `$FF` matches out-of-bounds pull-up reads without per-read `Option` checks, and `has_reversed` is updated on every `map()` and savestate load (`non_power_of_two_and_tiny_roms_pad_with_ff_and_keep_sha1`, `janggun_bit_reversal_flag_tracks_reversed_windows`) |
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

### 2026-12-15 pass (VDP write queue, Mode 4, cartridge, and mixer)

Comparing baseline `57ad8fd` against `88d56c6` (`msemu-dev run GAME --frames 3600 --plays`) on the
same **AMD Ryzen 9 5950X** (pinned to CPU 4 with `taskset -c 4`, 3 alternating rounds under
`--quiet` idle CPU; self-check noise floor `1.001x`). All 14 benchmark titles (2,400 frames
`compare` and `reload`) plus 29 sampled SMS, 31 Game Gear, 8 Japanese SMS FM, and 8 PAL SMS runs
(600 frames) matched with zero differences:

| Run | Before | After | Of the old time | Speedup |
|---|---:|---:|---:|---:|
| *Sonic The Hedgehog*, Master System | 166.6 us | 151.1 us | 0.91 | 1.103x |
| *Phantasy Star*, Master System (US) | 155.3 us | 142.9 us | 0.92 | 1.087x |
| *Phantasy Star*, Japanese Master System (FM) | 273.3 us | 264.4 us | 0.97 | 1.034x |
| *Wonder Boy III*, Master System | 164.4 us | 154.4 us | 0.94 | 1.065x |
| *Alex Kidd in Miracle World*, Master System | 155.5 us | 140.4 us | 0.90 | 1.108x |
| *R-Type*, Master System | 192.2 us | 174.1 us | 0.91 | 1.104x |
| *Space Harrier 3-D*, Master System | 273.9 us | 266.6 us | 0.97 | 1.027x |
| *Power Strike*, Master System | 172.6 us | 158.2 us | 0.92 | 1.091x |
| *Micro Machines* (Codemasters), Master System | 170.0 us | 174.1 us | 1.02 | 0.976x |
| *Sonic The Hedgehog*, Game Gear | 200.6 us | 187.7 us | 0.94 | 1.069x |
| *Shinobi*, Game Gear | 188.9 us | 177.3 us | 0.94 | 1.065x |
| *Gunstar Heroes*, Game Gear | 202.1 us | 191.8 us | 0.95 | 1.054x |
| *GG Aleste*, Game Gear | 184.4 us | 170.5 us | 0.92 | 1.082x |
| *Shining Force*, Game Gear | 193.3 us | 184.4 us | 0.95 | 1.048x |

Over all 14 runs, this pass takes **0.939 of its old time** (**1.065x** geometric mean speedup,
median **1.067x**, range **0.976x** to **1.108x**) while retiring **-23.79%** fewer user
instructions (`perf stat -e instructions:u`, -15.5% to -27.0% across all 14 titles). Thirteen of
14 titles are faster (strongest on PSG Master System titles at +6.1% to +9.7%, +4.6% to +7.6% on
Game Gear, and +3.3% on FM-active Japanese Master System); *Micro Machines* (Codemasters) showed a
-2.4% wall-clock outlier despite retiring -25.4% fewer instructions.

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
- **What is left:** with the VDP write queue, Mode 4 hoisting/`planes4` sprites, padded cartridge
  indexing, and FM-off bypass in place, remaining frame time is split primarily between the Z80
  core, active Mode 4 scanline rasterization, and YM2413 synthesis where FM is enabled.
