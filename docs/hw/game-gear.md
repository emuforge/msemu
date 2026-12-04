# The Game Gear

Sega's handheld is a Master System inside: the same Z80 at the same clock, 8 KB of RAM, a cartridge
slot with the same mappers, and a VDP, the 315-5378, that is a Master System II's with more colours.
Around that it has its own parts: a colour LCD of 160 x 144 dots, a Start button in the place of the
pause button, stereo sound for headphones, a link port for a cable to a second Game Gear, and no
controller ports. Its cartridge decides whether it runs as a Game Gear or as a Master System.

This page is about the machine. The VDP's side of its screen is in [the video chip](vdp.md#the-game-gear),
and its stereo in [sound](sound.md#the-psg). In the code, the Game Gear is `Console::GameGear` and
`Console::GameGearJapan` in `crates/msemu-core`.

## Where the facts are from

- **Charles MacDonald's documents** on SMS Power!: his Master System technical notes and his VDP
  documentation, section 14 (the Game Gear's screen), and the power-on values of ports $00 to $06.
- **SMS Power!'s development wiki:** "I/O port map" for the Game Gear, "Start Button", "Region
  Detection", "GG VDP", "Game Gear LCD", and the Game Gear's stereo on its "SN76489" page. They name no
  authors.
- **The forum topic "Game Gear SMS mode video scaling"** on SMS Power!, by Maxim, benryves, enik and
  ccovell.

## Its two modes

- **Its own mode,** for Game Gear cartridges: the screen shows a window of the picture, colours have 12
  bits, and ports $00 to $06 are there.
- **The Master System's mode,** for Master System games: the VDP shrinks the whole picture onto the
  screen, colours are the Master System's 6-bit ones, and ports $00 to $06 are not there (they read $FF).
  The Start button is the pause button, on the Z80's `/NMI`.

On the console, the cartridge chooses: the adapter for Master System cartridges, and the few Game Gear
cartridges that run in that mode, ground a pin ("GG VDP": "enabled by the cartridge hardware"). A file
has no such pin. **msemu takes the header's region code:** a Game Gear whose cartridge's header says
Master System (code 3 or 4) runs in the Master System's mode, and any other in its own. The mode is set
when the game is loaded, and does not change.

## Its ports

In its own mode the Game Gear has these first ("I/O port map", "Start Button", "Region Detection"):

| Port | Read | Write |
|---|---|---|
| $00 | bit 7 the Start button (0 while pressed), bit 6 the region (0 on a Japanese Game Gear); the other bits read 0 (a guess) | nothing |
| $01 to $05 | the link port: what was last written | kept |
| $06 | $FF | the stereo register ([sound](sound.md#the-psg)) |

**The pads** are at $DC and $DD as on the Master System, and at $C0 and $C1 too; the other ports from
$C0 to $FF read $FF. $DD's reset bit always reads 1, as there is no reset button. The rest of the ports
are the Master System's ([the Z80's ports](cpu.md#ports)), but the memory is always on, whatever port $3E
says.

At power on, ports $01 to $05 hold $7F, $FF, $00, $FF and $00, and $06 is $FF (MacDonald).

## Its screen

- **In its own mode** the screen is the 160 x 144 dots in the middle of the VDP's 256 x 192 picture:
  columns 48 to 207 and rows 24 to 167, whatever the picture's height. Colour RAM holds 32 colours of
  12 bits, written as two bytes each.
- **In the Master System's mode** the VDP drops the first and last 8 columns, and makes two of the
  screen's dots from each three of the picture's by the screen's red, green and blue stripes, and two
  rows from each three. A 192-line picture has 8 rows of the backdrop above and below it; a 224-line one
  loses 4 rows at the top and the bottom. How a real screen mixes three rows into two is not settled;
  [the video chip's page](vdp.md#what-msemu-does-not-know) says what msemu does.

Either way the core gives a picture of 160 x 144, which the app shows at that shape.

## Its stereo

The Game Gear's sound chip has a register at port $06 that puts each channel on the left, the right or
both, for its headphones. The speaker is mono and plays every channel. msemu gives the headphones' sound.
There is no FM chip.

## The link port

Two Game Gears talk through a cable: ports $01 to $05 hold its parallel data, the direction of its lines,
and a serial port's data and status. **msemu has nothing at the other end.** It keeps what is written to
the five ports and gives it back, and nothing arrives: no data comes in, and no NMI for it. How the
registers act bit by bit, the serial port's speeds and its NMI are not in any document that was read.

## No region, no PAL

A Japanese Game Gear reads bit 6 of port $00 as 0, and one from elsewhere as 1; that is all that games
can see of the region. **The Game Gear always runs at NTSC's 60 frames a second** in msemu, whatever the
"Video" setting says. MacDonald was not sure that PAL Game Gears exist, and none of the documents read
describes one (a guess).

The later Game Gears have a BIOS that shows a message and checks the header. msemu never uses it, and
starts the cartridge as the first Game Gears do ([starting without a BIOS](boot.md)).

## How a Game Gear game is told from its file

**When the "Console" setting is "Auto"** (the app's default), the app chooses:

1. **A `.gg` file is a Game Gear cartridge,** whatever its header says, as many Game Gear cartridges'
   headers do not say so. It runs on the Game Gear in its own mode: the Japanese one if the header says
   Japan, the one from elsewhere otherwise. A `.zip` with a `.gg` file in it is the same; if it also has a
   `.sms` file, the `.gg` one is taken.
2. **A `.sms` file is a Master System cartridge.** If its header is for the Game Gear, it is one of the
   Game Gear cartridges that run in the Master System's mode (No-Intro's Game Gear set keeps those as
   `.sms` files), so it runs on that Game Gear, in that mode. Otherwise it runs on the console that its
   header is for ([the consoles](consoles.md#auto)).

The cartridge chooses the mode by a pin on the real console. A ROM's file is the only trace of that pin
here, so the file's name decides it (`Settings::game_gear_file`), and the header only when the file does
not say.

## An example: pressing Start

1. **The player presses Start.** At the start of the next frame, the app gives the core the buttons
   that are held.
2. **In its own mode,** the core keeps that, and nothing else happens. When the game reads port $00, bit
   7 is 0, for as long as Start is held.
3. **In the Master System's mode,** the press is an edge on `/NMI`: the Z80 goes to $0066 once, at the
   start of that frame, as a Master System's pause button does. Port $00 is not there.
