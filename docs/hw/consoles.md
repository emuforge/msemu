# The consoles and regions

msemu is six consoles, which a game can tell apart. The "Console" setting chooses one, or "Auto" lets the
cartridge's header choose. In the code they are `msemu_core::Console`.

## Where the facts are from

- **SMS Power!'s development wiki:** "Peripheral Ports", "Region Detection", "Audio Control Port",
  "BIOS", "ROM Header", "3D Glasses" and "Clock Rate". They name no authors.
- **Charles MacDonald's documents** on SMS Power!: his Master System technical notes and VDP
  documentation.

## The six

| Console | Video chip | FM | Reset button | Region | Video |
|---|---|---|---|---|---|
| **Master System** (outside Japan) | 315-5124 | no | yes | export | NTSC or PAL |
| **Master System II** | 315-5246 | no | no | export | NTSC or PAL |
| **Master System (Japan)** | 315-5124 | built in | yes | Japan | NTSC or PAL |
| **Mark III** | 315-5124 | the FM Sound Unit | yes | Japan | NTSC or PAL |
| **Game Gear** (outside Japan) | 315-5378 | no | no | export | NTSC |
| **Game Gear (Japan)** | 315-5378 | no | no | Japan | NTSC |

**What a game can see of the difference:**

- **The video chip.** The 315-5246 and the Game Gear's chip draw pictures of 224 and 240 lines, and have
  lost the 315-5124's mask bits; the 315-5124 shows its "invalid text mode" where the others show the
  taller pictures ([the video chip](vdp.md)).
- **The FM chip**, and port $F2 ([sound](sound.md#port-f2)). On the Mark III, port $F2 keeps only its
  bit 0, so that FM and the PSG are one or the other.
- **The reset button,** which is only bit 4 of port $DD. Where there is none, it reads 1. The app's reset
  holds it for a tenth of a second where there is one, and otherwise turns the console off and on
  ([controllers](controllers.md#the-control-pad)).
- **The region,** below.
- **The Game Gear** is another machine around the same parts ([the Game Gear](game-gear.md)).
- **The Mark III's ports** have ground where the others have TH, so a Light Phaser's sensor does nothing
  there ([controllers](controllers.md#the-light-phaser)).

None of them has a BIOS in msemu ([starting without a BIOS](boot.md)), and so none has the card or
expansion slot, which nothing is plugged into here.

**NTSC and PAL** are the "Video" setting. NTSC has 262 lines a frame and 59.92 frames a second, PAL 313
and 49.70, from master clocks of 53.693175 and 53.203424 MHz ("Clock Rate"). A game can see it in the V
counter and in the time between interrupts. The Game Gear is always NTSC (a guess, [its page](game-gear.md#no-region-no-pal)).

## How a game finds the region

**On the Master Systems and the Mark III,** with port $3F. A game makes the TH lines outputs and sets
them high, then reads them at port $DD's bits 6 and 7. Outside Japan they read back as they were set. On
a Japanese console a TH line that is an output reads 0 ("Region Detection", "Peripheral Ports"; the page
calls the Japanese wiring "presumed"). msemu does this on the Japanese Master System and the Mark III.

**On the Game Gear,** in its own mode, bit 6 of port $00 is 0 on a Japanese one and 1 on others.

## Auto

**When the "Console" setting is "Auto"** (the default), the cartridge's header chooses. Its region code
is the high four bits of the last byte of "TMR SEGA" at $7FF0, $3FF0 or $1FF0 ([cartridges](cartridges.md#the-header)):

| Region code | Console |
|---|---|
| 3 | the Japanese Master System |
| 4 | the Master System II |
| 5 | the Japanese Game Gear |
| 6, 7 | the Game Gear |
| none, or any other | the Master System II |

- **The Master System II** is our choice for export cartridges and for those without a code: it shows
  every mode that games from outside Japan use, the taller pictures too.
- **The Japanese Master System** for code 3, which has the FM chip. Many games from Japan only have
  no region code, and so start on the Master System II, without FM. Choose "Master System (Japan)" or
  "Mark III" for their FM music, or for the Paddle that was sold in Japan.
- **A `.gg` file** is a Game Gear game, whatever its header says ([the Game Gear](game-gear.md#how-a-game-gear-game-is-told-from-its-file)).

The menu shows the console that was chosen. A change of the "Console" or
"Video" setting waits for a reset, since it is another console.

## What is not here

- **The Mega Drive** with its Power Base Converter, which runs Master System games with its own VDP, and
  the Korean and Brazilian consoles' own chips.
- **A Mark III without its FM Sound Unit.**
