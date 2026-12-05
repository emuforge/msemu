# The FM sound chip (YM2413)

The Japanese Master System has Yamaha's YM2413, also called OPLL, on its board, and the Mark III
gets one from its FM Sound Unit. It plays nine FM channels of two operators each, or six channels and
five rhythm sounds. Each channel plays one of 15 instruments built into the chip, or the one
instrument that a program writes into it. Forge's crate [`forge-ym2413`](https://github.com/emuforge/forge/blob/main/crates/forge-ym2413/README.md) emulates it and knows no console.

The Z80 writes the chip's address at port $F0 and its data at port $F1; it cannot be read. Port $F2
chooses what is heard and tells a program whether there is FM: that port is the machine's, and the
core has it ([sound](sound.md#port-f2)). The chip runs on the Z80's clock (3.579545 MHz on NTSC
machines) and makes one sample every 72 clocks: 49,716 a second.

## Where the facts are from

- **Yamaha's YM2413 Application Manual**, which Maxim turned into a web page on
  [SMS Power!](https://www.smspower.org/maxim/Documents/YM2413ApplicationManual): the registers, the
  bus and its waits, the rates and the key scale, the rhythm mode, and how the chip puts its sound
  out. It gives no numbers for the built-in instruments.
- **The measurements in [andete's YM2413 repository](https://github.com/andete/ym2413)**, by the
  openMSX team (2015 to 2020). They drove a real YM2413 from a microcontroller, read its output pins
  with an ADC, and wrote up each finding: the DAC's levels, the sine and exponent tables, the phase
  counter, the envelope in detail, the tremolo and vibrato, how the two operators work together,
  feedback, and the rhythm sounds. Most of what follows is theirs.
- **Matthew Gambrell and Olli Niemitalo, "OPLx decapsulated"**: the formulas of the log-sine and
  exponent ROMs of Yamaha's OPL2 and OPL3, which andete's notes found to hold on the YM2413.

No other emulator's code was read for it. The crate's `README.md` lists what it rests on, and each
rule in its code names its source.

## The built-in instruments

The 15 melodic instruments and the 3 rhythm instruments are in the chip's ROM. No measurement of
them was published apart from emulators, so they are a part that is ported (the owner's decision):
they come into the crate as data, 18 sets of the 8 bytes that registers $00 to $07 hold, from a crate
of their own with its source's license and credit (`ATTRIBUTION.md`). The FM chip's code was written
without reading that source. A rhythm instrument holds two sounds where it has two: the high hat or
the tom-tom takes the modulator's bytes, the snare drum or the top cymbal the carrier's.

## Registers

The chip has an address latch and these registers. All are cleared to 0 at power on (the manual,
III-1).

| Address | Bits | What |
|---|---|---|
| $00, $01 | AM, VIB, EG-TYP, KSR, MULTI (4) | the user's instrument: modulator ($00) and carrier ($01) |
| $02 | KSL (2), TL (6) | the modulator's key scale level and total level |
| $03 | KSL (2), –, DC, DM, FB (3) | the carrier's key scale level, the half-sine waves of the carrier (DC) and modulator (DM), feedback |
| $04, $05 | AR (4), DR (4) | attack and decay rates |
| $06, $07 | SL (4), RR (4) | sustain level and release rate |
| $0E | –, –, RHYTHM, BD, SD, TOM, TOP-CY, HH | rhythm mode and the five rhythm keys |
| $0F | | the test register; "normally all 0" |
| $10–$18 | F-number, low 8 bits | each channel's pitch |
| $20–$28 | –, –, SUS, KEY, BLOCK (3), F-number's bit 8 | sustain, key on, octave |
| $30–$38 | INST (4), VOL (4) | instrument (0 is the user's) and volume |

In rhythm mode, $36 to $38 hold volumes instead: the bass drum in $36's low bits, the high hat and
snare drum in $37's high and low bits, and the tom-tom and top cymbal in $38's.

andete found that $19 to $1F, $29 to $2F and $39 to $3F act as the registers nine below them ($19 is
$10). Nothing is known of $08 to $0D or $40 and up; here they do nothing. The address stays until
the next address write, so a program can write one register again and again with data bytes alone
(the manual, III-1).

**Waits.** After an address write a program has to wait 12 clocks before the data write, and after a
data write 84 clocks before the next write (the manual, II-4, table II-2; "if the wait time is not
observed data will be uncertain"). The chip holds nothing: the program waits. andete explains the
84 by the registers being shift registers that turn once every 72 clocks. The crate exports both
numbers (`ADDRESS_WAIT`, `DATA_WAIT`); it does not punish a write that comes too soon.

## Channels, operators and time

The chip has a single operator unit and works out its 18 operators one after another, 4 clocks
each: the modulators of channels 0 to 2, their carriers, the modulators of 3 to 5, and so on. Its
DAC puts out each channel in its own slot, the melody on the MO pin and the rhythm on the RO pin.
The machine's analogue side smooths those slots into one signal.

In each operator, a phase counter says where in a sine wave it is, an envelope says how loud it is,
and the two meet in a pair of tables: a sine in logarithms, then an exponent. In a channel, the first
operator (the modulator) changes the phase of the second (the carrier), which is what is heard.

## The phase

Each operator has a 19-bit phase counter: 10 bits of where in the sine it is (1,024 steps a wave) and
9 bits of fraction. Every sample it moves by

    ((F-number × M) << BLOCK) >> 1

where M is twice the manual's multiplier (½, 1, 2, … 10, 10, 12, 12, 15, 15 for MULTI 0 to 15). andete
measured this for many settings up to the highest, where the step needs 20 bits and the top one is
lost. A phase counter starts again at 0 when its envelope's attack starts.

**Vibrato** (VIB) adds to `2 × F-number` a small triangle and halves the result once more: 0, +p/2,
+p, +p/2, 0, −p/2, −p, −p/2, where p is the F-number's top three bits, each for 1,024 samples. So it
repeats every 8,192 samples, 6.07 Hz (the manual says 6.4 Hz), about 14 cents at the top of the range.
andete measured the timing and the row of the highest F-numbers (0, +3, +7, +3 …); that the
other rows follow the same rule is his description, not a measurement.

## The operator

The sine table holds −log2 of a quarter sine in 256 steps, times 256 (from 2,137 to 0); the
exponent table holds 2^x for x in 256 steps of a fraction, less 1, times 1,024 (0 to 1,018). Both are
computed here from those formulas, which reproduce every sample that andete measured. To make a
value, the operator mirrors the table for the second and fourth quarters, takes the sign from the
third and fourth, adds its attenuation to the logarithm (16 for each envelope step of 0.375 dB), looks
up the exponent of the fraction and shifts it by the integer part. The result is 13 bits in ones'
complement, so there is a +0 and a −0.

**Attenuation** is, in envelope steps and at most 127 (andete found it clipped there):

- for a carrier, 8 × VOL (3 dB a step);
- for a modulator, 2 × TL (0.75 dB a step);
- plus the key scale level, the envelope, and the tremolo where AM is set.

**Key scale level** (KSL) lowers high notes: 0, 1.5, 3 or 6 dB an octave for KSL 0 to 3 (on other
OPL chips 1 and 2 are swapped). It depends on the block and the F-number's top four bits. At block 7
and 6 dB an octave the 16 values are 0, 48, 64, 74, 80, 86, 90, 94, 96, 100, 102, 104, 106, 108, 110
and 112 steps (the manual's table, which andete measured); each block lower takes 16 off, nothing goes
below 0, and the slower slopes are a half and a quarter. Here they come from a rule that gives the
same numbers: `48 + 16 × log2(f)` rounded up to an even number.

**The half-sine wave** (DM, DC) keeps the first half of each wave and puts out −0 in the second
(andete saw −0, not +0).

**The modulator drives the carrier.** The modulator's 13-bit output is halved and doubled again,
which drops its lowest bit, and added to the carrier's 10-bit phase: at full level that is ±4,095,
four whole waves either way. The modulator runs one sample behind the carrier. With these rules
andete's model gave every sample that he measured, for any TL.

**Feedback** (FB) adds the modulator's last two outputs, halved, shifted right by `8 − FB`, to its
own phase. FB 0 is none; FB 7 is the most, and with TL 0 the sound turns to noise, which andete's
model followed exactly once its two stored outputs had settled.

**Silence from level 124.** Once an operator's envelope is at 124 or more, it puts out +0, whatever
its other attenuation (andete measured the carrier and the modulator).

## The envelope

The envelope is a 7-bit level, 0 the loudest and 127 the quietest, in steps of 0.375 dB (48 dB in
all; andete takes the manual's 0.325 dB for a misprint). It has four states, damp, attack, decay
and sustain; a carrier whose key is off is releasing, whatever its state.

- **Key on** starts the **damp** state: the level falls at rate 12 (about 10 ms over the whole range,
  as the manual says) until it is 124. Then the phase starts again at 0 and the **attack** begins
  from where the level is: from 124 after a damp, or from 127 after a release that had finished.
  With an attack rate of 15 the level is 0 at once.
- The **attack** ends at 0, and the **decay** falls at DR until the level's top four bits are SL: the
  sustain level is 8 × SL (3 dB a step). Because only the top bits are compared, a decay that jumps
  past 8 × SL stops one later, and an SL that is set above the level once the decay passed it is
  never met (andete tested both).
- In **sustain**, a sustained tone (EG-TYP 1) holds; a percussive tone (EG-TYP 0) falls at RR.
- **Release**: with the key off a carrier falls at rate 5 if SUS is set, else at RR in a sustained
  tone and 7 in a percussive one. It stops at 127.
- **A modulator does not release:** when the key goes off it goes on as before. It has a damp state
  like the carrier.

**Rates.** Each 4-bit rate R becomes `4 × R + Rks`, at most 63, and 0 when R is 0 (the manual). Rks
is the block's top two bits, or with KSR the block and the F-number's top bit, so that high notes
move faster.

**Timing** comes from one counter shared by all operators, one more each sample. For rates 4 to 51,
an envelope moves when the counter's low `13 − rate/4` bits are all 0, and then only on some turns:
the rate's low two bits choose 4, 5, 6 or 7 moves in 8 (andete found the exact patterns). A decay
moves one level at a time. Rates 0 to 3 never move. From rate 52 the envelope moves every other
sample or every sample, and from 56 every sample or by two levels; a rate's low bits say for how
many of 16 samples it takes the faster pace. Rates 60 to 63 move two levels a sample.

**The attack** follows a curve: each move takes the level x to `x − (x >> 4) − 1`, so it leaps at
first and creeps at the end. Slow rates move like a decay but four samples in a row each time; rates
48 to 59 move every sample, with `x − (x >> n) − 1` for n from 4 down to 1 as the rate rises. andete
found all this in 2017 after measuring many attacks sample by sample. Attack rates 0 and 15 pause an
attack that is under way: rate 15 acts only where the attack starts.

## The tremolo

AM lowers an operator by a triangle of 0 to 13 envelope steps (up to 4.875 dB): each level for 8
places on the way up and 8 down, 0 for 15 and 13 for 3, at 64 samples a place. One cycle is 13,440
samples, 3.7 Hz, as the manual says. andete measured the shape and the depth.

## Rhythm mode

Bit 5 of $0E gives channels 6, 7 and 8 to five rhythm sounds, which use the rhythm instruments and
the frequencies in $16 to $18 and $26 to $28 (the manual recommends fixed values there, but they are
free):

| Sound | Operator | Phase |
|---|---|---|
| Bass drum | channel 6, both | a normal channel of two operators |
| High hat | channel 7's modulator | made from phase bits and the noise |
| Snare drum | channel 7's carrier | made from a phase bit and the noise |
| Tom-tom | channel 8's modulator | its own phase |
| Top cymbal | channel 8's carrier | made from phase bits |

Each is keyed by its bit in $0E or by its channel's key bit (andete found them OR'ed). A sound of one
operator takes its volume from $37 or $38 instead of TL, and releases when its key goes off.

andete found the phases by measurement. With `m` the high hat's phase and `c` the top cymbal's, and
`x = (c5 ^ c3) | (m7 ^ m2) | (c5 ^ m3)` (bits of the 10-bit phases):

- **top cymbal:** a quarter or three quarters of the wave, chosen by `x`: always at full scale,
  positive or negative;
- **high hat:** `x` chooses the half, and whether `x` differs from the noise chooses between two
  places in it ($D0 or $34);
- **snare drum:** bit 8 of the high hat's phase chooses the sign, and the noise whether it is at
  full scale or at 0.

**The noise** comes from a 23-bit shift register (x^23 + x^9 + 1) that steps once for each operator,
18 times a sample; the high hat reads it in its slot and the snare drum three steps later. andete
first found the sequence one sound sees, x^23 + x^9 + x^8 + x + 1, then found that it steps per
operator when he played both sounds at once. A test here checks his measured bits.

**Each rhythm sound is put out twice** in a sample, "since the level of percussive sounds seems
lower" (the manual, III-4): 6 dB louder than a melody channel at the same settings.

## The DAC and the sound msemu makes

The DAC has 9 bits. andete measured 512 levels in a slot, with +0 and −0 very close together, and
judged that they would be one level on an ideal chip: here both are 0, so each slot is −255 to +255.

**What is summed.** A sample here is the sum of the 18 slots of its 72 clocks: nine channels, or six
channels and each rhythm sound twice, with the MO and RO pins counted alike. That is the mean of the
signal over those clocks, times 18. **The level is our design:** each DAC step is 3 sample units
(`LEVEL`), so the sound stays within ±12,240 even with every rhythm sound at full scale, and
the SN76489 (`forge-sn76489`) (−12,288 to +20,480) can be added without leaving 16 bits. How loud the chip is
against the PSG on a real machine was not measured.

**It runs late and in batches.** The chip is behind the Z80 until a write or `Opll::run_to` names a
time; then it makes every sample that starts before it, and the write takes effect from the next
sample on. A test makes random writes in one batch, in many small ones and one sample at a time, and
gets the same sound. Samples start at clocks 0, 72, 144 and so on since power on. The buffer is made
once with room for 4,096 samples; what comes after a full buffer is dropped until the core takes the
sound. Savestates hold the registers, the operators, the feedback, the counters and the noise
register, in a section `OPLL`; the instruments, the tables and the sound already made are not in
them. `Opll::set_muted` leaves channels or rhythm sounds out, for tests and listening.

It made a second of sound in about 1/30 of a second of one core when it was written (a release
build, all nine channels playing; measured once).

## Gaps and guesses

- **The built-in instruments** come from outside (see above). The rhythm instruments are a guess:
  the three drum instruments in the ROM of the VRC7, a derivative of the YM2413 that cannot play
  them, as emu2413 has them (`ATTRIBUTION.md`).
- **The order inside a sample** is ours where no source gives it: an operator's key is seen, its
  state changes, its output is made from the level and phase of that moment, then its envelope
  steps. The rhythm sounds take their phase bits from the phases of the same sample, although the
  slots come at different times.
- **The state at power on**: every envelope at 127, every phase and counter at 0, the noise register
  at 1. Only the registers are documented (cleared).
- **Where in the counter's cycle** the tremolo moves on, and where the faster samples of the fastest
  decay rates fall, cannot be seen from outside; ours are guesses that give andete's patterns.
- **The snare drum's phase bit**: andete could not tell whether it is bit 8 of channel 7's modulator
  or carrier. A model that he compared his results with uses the modulator (the high hat), and so
  does msemu.
- **Attack rate 15**: andete set the register to 15. Whether the chip looks at the register or at
  the effective rate (60 and more, which a high key scale also reaches) is a guess: here the
  effective rate.
- **AR equal to DR**: andete saw the first decay step come at once or after one sample, and noted
  that it needs more study. The rules here do not do that.
- **The sound of one operator in rhythm mode releasing** with its key is our reading of andete's
  "that operator always acts like a carrier".
- **Switching rhythm mode while sounds play**, and the SUS bits of $26 to $28 in rhythm mode, were
  not measured (andete's open points).
- **The test register** ($0F) is kept but does nothing.
- **A write that comes too soon** works here; on the chip its data "will be uncertain".
- **The two output pins** are mixed alike; how a machine weighs them, its filters, and the chip's
  level against the PSG were not measured.
- **The DAC's own steps** are not even on a real chip (andete measured a curve that differs from chip
  to chip, and +0 a little apart from −0); msemu's are even.
