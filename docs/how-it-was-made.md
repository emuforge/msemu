# How it was made

AI agents wrote msemu together with a person. It is not a port of another emulator, but for
[one small part](#the-one-part-that-is-ported). It was written from public documents and tests, and from what
games do. This page says how that was done, with real examples, and what it can and cannot show. It is for
people who want to do the same, or who want to check it.

The general rules are in [the harness](https://github.com/emuforge/harness/blob/main/guides/from-scratch.md).
[The credits](../ATTRIBUTION.md) name the people whose research all of this rests on. Without their documents
and measurements, none of it would have been possible.

msemu was made together with sgemu, the SG-1000 emulator, by the same person and agents in the same days. The
two share the Z80 and the sound chip, which are forge's.

## What the person decided, and what agents did

| The person (an owner of emuforge) | Agents |
|---|---|
| to write it from scratch, and its license, **MPL-2.0**, before any code | the survey before that: which documents, test data and programs there are, under which licenses, and where the documents stop |
| **that the chips every Z80 console shares are crates of their own,** in forge | wrote the interfaces between the parts first, so that agents could write the chips at the same time |
| **that a cartridge's mapper comes from our own table and from what the cartridge does,** and from no other emulator's list | wrote the ways to find a mapper, and the lab that records which one each cartridge had |
| **that the YM2413's built-in instruments are ported,** from which source, and later (2026-12-04) **to include emu2413's VRC7 rhythm patches as a guess** rather than silence | surveyed the sources by their licenses alone, before anyone read their code, and ported only what was decided |
| what is in the database: retail games, Tec Toy's Brazilian ones too, Game Gear games as titles of their own, and no photo programs | built the lab that makes the database's results, and tried it on a few games |
| the logo, from drawings of the console's red control panel and its "power on" arrow | wrote all of the code, the tests and these pages |

The games are the person's own. They stay where they are, and are only read, in memory. Nobody compared
anything with a real console, as there was none to compare with, and nobody has played a game to its end.

## Which sources, and why

| Used | Not used |
|---|---|
| public documents about the hardware: Charles MacDonald's documents, SMS Power!'s pages, FluBBa's measurements, andete's measurements of the YM2413 | the source of any emulator of these consoles, or of a Z80, Sega VDP, SN76489 or YM2413 inside one, in any language, an FPGA's design too, but for the part below |
| data sheets and manuals that a chip's maker published: TI's, Zilog's, Yamaha's | the console maker's manuals and development kits, and documents of unstated origin that look like them |
| test data and test programs whose license allows it | the BIOS ROMs, and disassemblies of them |
| what games do, seen from outside | a chip's ROM read from its die, and lists of boards for each game that other emulators keep |

- **Why no emulator's source, even under a license that would allow it?** Its rules would come without their
  reasons, and its mistakes with them. This core's license would also rest on code whose history nobody here
  knows. Facts about hardware have neither problem.
- **Facts are taken, and text, code and tables are not.** The YM2413's log-sine and exponent tables are
  computed from published formulas in `chip-ym2413` (now forge's `forge-ym2413`), and not copied from anyone's table.
- **Where the documents stop, the code says "guess".** Each chip's page lists its own, and
  [Status](status.md) the rest.

## The one part that is ported

The YM2413 has 15 instruments built into its ROM, and 3 for its rhythm. No public measurement of them was
found. So an agent surveyed where they could come from, **reading only licenses, READMEs, file names and what
each project says of its values' origin,** before anyone read code. The person then chose:

- **The 15 melodic instruments come from emu2413, by Mitsutaka Okazaki (MIT),** whose author says that he
  estimated them from recordings of a real chip, and not from its ROM. That is his account; we did not check
  it. They are in a crate of their own, `opll-patches` (now forge's `forge-opll-patches`), with his license and credit. The agent who ported them
  did not write the FM chip, and the agents who wrote the FM chip did not read emu2413.
- **The 3 rhythm instruments were silent at first.** emu2413 marks its rhythm values as taken from the VRC7, a
  related chip whose ROM was read from its die. A chip's ROM was not used here, so the person chose silence
  until a source that fits the rules was found. Later (2026-12-04) the owner chose emu2413's rows, a guess,
  so that the rhythm sounds are heard.
- **A readout of the YM2413's own ROM, from a die photograph, exists.** The person chose the estimates
  instead.

## How it was built

### Interfaces first, and chips in parallel

The master clock is divided by 5 for the VDP and by 15 for the Z80, so the time of every chip is in whole
numbers of the VDP's clock: a Z80 cycle is 3 of them, a dot 2, a line 684. Every access names the cycle it
is in, and the chip it reaches catches up first ([Architecture](architecture.md)). With that written down,
agents wrote the video chips and the FM chip at the same time, each in its own crate, while the core was
written against the interfaces. The Z80 and the sound chip were already done for sgemu.

### Tests before the parts were joined

- **The video chips** are drawn late, a whole span at a time. A test runs random accesses on each chip, NTSC
  and PAL, and the Game Gear in both its modes, once late and once a dot at a time, and compares every read,
  every picture and the saved state.
- **The FM chip's** envelopes, noise and timing are checked against andete's published measurements of a
  real chip. Where his numbers and Yamaha's manual differ, his are used, and the page says so
  ([the FM chip](hw/fm.md)).

### What the test programs found

- **ZEXDOC and ZEXALL for SMS** check every Z80 instruction against values from a real console. All 79 of
  their checks pass.
- **FluBBa's SMS VDP Test** checks the video chip's timing against his measurements. At first it showed nine
  rows wrong. Three faults were in the chip: the H counter's steps of two dots and its jump, the line counter
  counting a line earlier, and the collision flag's delay. One was in the console: port $3F latches the H
  counter when TH rises, not when it falls, which the test's own row "HC change on TH 0->1" shows. Four rows
  still disagree, where the test's readme and the documents disagree with each other; they are listed in
  [the video chips](hw/vdp.md). Both programs are fetched at test time, as they have no license that lets
  them be here.

### Finding a Game Gear game

Many Game Gear cartridges do not say in their header that they are for the Game Gear. Their files do: they
end in `.gg`. So the app opens games by their path, through a way that forge's app already had, and a `.gg`
file is a Game Gear game whatever its header says ([the Game Gear](hw/game-gear.md)).

### The FM unit's loudness

Japanese games find the FM unit and play their music on it. The FM chip made it about a tenth as loud as the
same music on the PSG. Nobody has published how loud the two are on a real console, so msemu mixes the FM chip
eight times louder, which brings the two to about the same peaks. That is our choice, and the code says so.

### The Light Phaser

How soon the gun's sensor answers, and how wide it sees, are not measured anywhere public. They were fitted to
a screen where a game takes the box that is shot: with the values in the code, the box under the aim is taken,
to its edges ([Controllers](hw/controllers.md)). The values are marked as guesses.

## What it can show, and what it cannot

- **It can show that each chip does what the documents and tests say,** and that a run is the same every time
  and from a savestate. Anyone can repeat each test with the commands in [Development](development.md).
- **It cannot show what the documents do not say.** Where they stop, the code says "guess", and a real console
  would settle it. Nobody here had one.
- **What games do is in the compatibility database,** with pictures as evidence, and not on this page.
