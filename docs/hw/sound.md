# Sound

Every one of these consoles has a sound chip inside its VDP: Sega's kind of Texas Instruments'
SN76489, the PSG. The Japanese Master System also has Yamaha's YM2413 FM chip on its board, and the
Mark III gets one from its FM Sound Unit. Port $F2 says which of the two is heard. This page is about
the two together; the chips themselves have their own pages:

- **The PSG:** forge's [`forge-sn76489`](https://github.com/emuforge/forge/blob/main/crates/forge-sn76489/README.md),
  which sgemu uses too, and [sgemu's page on it](https://github.com/emuforge/sgemu/blob/main/docs/hw/psg.md).
- **The FM chip:** forge's [`forge-ym2413`](https://github.com/emuforge/forge/blob/main/crates/forge-ym2413/README.md),
  which nesemu uses too for the VRC7, and [its page](fm.md).

The machine's side, the ports and the mix, is in `crates/msemu-core/src/bus.rs` and `lib.rs`.

## Where the facts are from

- **SMS Power!'s development wiki:** "Audio Control Port", "FM Chip Detection", and its "SN76489" page,
  with the Game Gear's stereo register.
- **Charles MacDonald's Master System technical notes,** section 7: the FM unit's ports.

## The PSG

Three square waves and a noise channel, each with its own volume. The Z80 writes it at any port with
A7 at 0 and A6 at 1 ($7E and $7F); it cannot be read. Sega's kind has a 16-bit noise register that
feeds back bits 0 and 3, and no READY line, so a write never holds the Z80. It runs on the Z80's clock
and steps once every 16 clocks; msemu takes the mean of five steps as one sample, every 80 clocks:
44,744 samples a second on NTSC and 44,336 on PAL.

**On the Game Gear,** port $06 says which channel is heard on which side: bits 0 to 3 put channels 0
to 3 on the right, and bits 4 to 7 on the left. It is $FF at power on, everything on both sides. msemu
always gives the sound as the headphones have it; the Game Gear's speaker plays every channel, and is
not there. Port $06 is there only in the Game Gear's own mode.

## The FM unit

The YM2413 plays nine FM channels, or six and five rhythm sounds. The Z80 writes its register's
address at $F0 and the data at $F1; it cannot be read. It runs on the Z80's clock and makes a sample
every 72 clocks: 49,716 a second on NTSC. msemu has it on the Japanese Master System and the Mark III,
and on no other console. [Its page](fm.md) says how it works, and why its rhythm instruments are a guess.

## Port $F2

Port $F2 is the FM unit's, on the consoles that have one ("Audio Control Port"). Its two low bits say
what is heard:

| $F2 | Heard |
|---|---|
| $00 | the PSG (at power on) |
| $01 | the FM chip |
| $02 | nothing |
| $03 | both |

On the Mark III it is one or the other: only bit 0 is kept, so $02 is the PSG and $03 the FM chip.
Without an FM unit the port is not there, and the PSG is always heard.

**How a game finds the FM unit.** A read of $F2 gives back its two bits, but only while the I/O chip is
off; otherwise it reads as port $DC ([the Z80's ports](cpu.md#ports)):

1. The game reads $C000, where the BIOS left the last value of port $3E ([starting without a
   BIOS](boot.md)), and writes it back to $3E with bit 2 set: the I/O chip is off.
2. It writes a value to $F2 and reads it back, a few times with different values. Where they come back,
   there is an FM unit. Where there is none, the reads give $FF.
3. It writes $3E's value back, and writes $F2 again for what it wants to hear.

## The mix

At the end of each frame msemu runs both chips to the frame's end, and mixes:

1. **The PSG's samples set the rate,** 44,744 a second on NTSC, left and right.
2. **The FM chip's sound is placed on them.** For each PSG sample, msemu takes the FM chip's sound at
   the same time, on a straight line between the two FM samples around it. Both are counted from the
   first sample of each that the frame made.
3. **It is made louder by `FM_GAIN`,** which is 8, and added to both sides: the FM chip is mono.
4. **Port $F2's bits** say whether each is in the sum, as above. The sum is clipped to 16 bits.

**`FM_GAIN` is our choice, not a measurement.** How loud the FM chip is against the PSG on a real
Japanese Master System was not measured by anybody whose results were read. With 8, music peaks about
as high on FM as on the PSG. That was measured with `msemu-dev run --plays` over 5,000 frames: Phantasy
Star (Japan) peaked at 9,160 on a Japanese Master System with FM, and at 11,012 on a Master System II
with the PSG; Ys (Japan) peaked at 8,656 with FM. A peak says nothing of how loud the music sounds, and
nobody compared it by ear with a console. At this gain the FM chip alone can go past 16 bits when many
of its channels are loud at once; then the sum is clipped.

## An example: one note on FM

1. **The game writes $20 to $F0:** the address of channel 0's key and octave. The bus runs the FM chip
   to the cycle of the write first: it makes every sample before it, with the registers as they were.
2. **It waits,** as Yamaha's manual says it has to: 12 clocks after an address and 84 after data. The
   chip holds nothing; a program that does not wait is not punished.
3. **It writes $16 to $F1:** key on, block 3. The note starts with the next FM sample.
4. **At the end of the frame** both chips are run to the frame's end, and the FM samples are placed on
   the PSG's, as above. If $F2 is $01 or $03, the note is heard.

## What is not here

- **The analogue side:** the capacitors and filters of each console, the Master System II's clipping of
  the PSG's loudest levels that SMS Power!'s page reports, and the balance of the two chips (above).
- **The Game Gear's speaker** (above).
- **The counter in $F2's bits 7 to 5** (MacDonald, on the SMS Power! forums): they read 0.
- **The FM chip's rhythm instruments** are a guess ([its page](fm.md#gaps-and-guesses)).
- **The two chips' samples** are lined up from the first of each in a frame, which can be up to 80
  clocks apart: the FM sound can move by up to about 22 µs against the PSG from one frame to the next. Nobody has heard a
  difference, and it is not measured.
