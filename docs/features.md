# Features

msemu has the
[base](https://github.com/emuforge/harness/blob/main/guides/commandments.md#the-base)
that every emuforge core has, and emulates the hardware of the Master System, the Mark III and the Game
Gear. **State** is *done*, *started*, *planned*, *to be surveyed*, or *not for this console* with the
reason. "In the app" means that the app has it; the app has not been tested as a player sees it yet
([status](status.md#commandments-not-kept-yet)).

## The base

| Feature | State |
|---|---|
| One binary with standard wrapping: standalone, `--core`, C API and libretro | started: standalone and `--core` are the app's, from forge, and the libretro core is `msemu-libretro`, forge's adapter. msemu does not export the C API yet. No binary is published yet |
| A game from its file on the command line, and the base's options | started: in the app, from forge. A `.sms` or `.gg` file, or a `.zip` with one in it |
| The menu overlay, from forge: pause, savestates, controls, settings, reset and quit | started: in the app |
| Window and fullscreen, aspect ratio, VSync, frame rate on screen, screenshots | started: in the app, from forge |
| Sound and volume | started: in the app |
| Gamepads on every port, plugged in at any time, and the keyboard | started: in the app, from forge. The mouse aims a Light Phaser and turns a paddle, and the right stick turns a paddle too |
| Standard button mapping, with every control able to be mapped again | started: the core gives its buttons and their default layout as data (1 south, 2 east, pause or Start on start, reset on select), and the paddle's axis; the mapping is forge's |
| The console's own saves | started: the cartridge's RAM, kept once the game has used it ([cartridges](hw/cartridges.md#the-games-saves)) |
| Ten savestate slots for each game, with pictures, and starting from a state | started: the core has savestates of the whole console, with a version for each section; the slots are the app's, from forge |
| Settings kept between runs, and changed while a game runs | started: in the app. What is plugged into each port and the 3-D glasses' option change at once; the console and the video wait for a reset, as they are which console it is |
| Rewind and fast forward, from forge | started: fast forward in the app (hold Tab). Rewind is planned, as forge does not have it yet |
| 3D picture options (render scale, antialiasing, anisotropic filtering) | not for this console: it draws in 2D |
| A widescreen setting | not for this console: it has none of its own |
| Rumble | not for this console: no controller of it rumbles |
| Disc speed | not for this console: it has no disc |
| A choice of CPU | not for this console: there is one way to run its Z80 |
| Asking the host for its performance profile | not for this console: it needs little of the machine ([performance](performance.md)) |

## The console's hardware

| Hardware | State |
|---|---|
| The usual file formats: `.sms`, `.gg`, and `.zip` with one in it | done |
| Files with a header that a copier added | not done: the file is read as it is ([cartridges](hw/cartridges.md#the-file)) |
| The Master System, Master System II, Japanese Master System, Mark III, Game Gear and Japanese Game Gear | done ([the consoles](hw/consoles.md)) |
| NTSC and PAL, Japan and export | done. The Game Gear is NTSC only (a guess) |
| Choosing the console from the header | done, with the file's name for the Game Gear ([the consoles](hw/consoles.md#auto)) |
| Starting without a BIOS | done ([starting without a BIOS](hw/boot.md)). The consoles' BIOS is never used |
| Sega's, Codemasters', Korean and MSX-style mappers | done, found without a list of games ([cartridges](hw/cartridges.md#how-a-mapper-is-found)) |
| The Nemesis and Janggun mappers | started: they are there, but only an entry in the table of boards chooses them, and it is empty |
| The 4 PAK and the newer Korean boards with many games | to be surveyed: not described in what was read |
| The cartridge's RAM, with its battery | done |
| The card slot | not done: a card's dump is loaded as a cartridge |
| The video chips, with the Game Gear's screen in both of its modes | done ([the video chip](hw/vdp.md)) |
| The PSG, with the Game Gear's stereo | done ([sound](hw/sound.md)) |
| The FM Sound Unit and the Japanese Master System's YM2413 | started: the melodic instruments and the rhythm sounds play; the rhythm instruments are a guess ([the FM chip](hw/fm.md)) |
| The control pad, the pause button and the reset button | done |
| The Light Phaser | done; its size, latency and brightness are guesses ([controllers](hw/controllers.md#the-light-phaser)) |
| The Paddle (HPD-200) and the paddle that export games look for | done ([controllers](hw/controllers.md#the-paddle)) |
| The 3-D glasses | done: the eye that the game opens is known, and the app can show one eye's pictures ([controllers](hw/controllers.md#the-3-d-glasses)) |
| The Sports Pad | planned, when its protocol is documented |
| The Handle Controller and the Rapid Fire Unit | to be surveyed: not described in what was read |
| The Game Gear's link port (Gear-to-Gear) | planned: it keeps what is written, and nothing is at the other end ([the Game Gear](hw/game-gear.md#the-link-port)) |
| The Mega Drive's Power Base Converter | not for this console: that is the Mega Drive |

## Extras

Everything else is an
[extra](https://github.com/emuforge/harness/blob/main/guides/commandments.md#extras):
an optional crate that plugs in. The plug points that msemu has are named here.
There are none yet. Playing back movies to test
the core is the lab's work.
