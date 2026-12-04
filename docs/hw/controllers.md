# The controllers

The Master System has two controller ports, A and B, each a 9-pin plug with four direction lines,
TL, TR and TH. The control pad, the Light Phaser and the Paddle plug into them; the 3-D glasses go
into the card slot (or a socket on the Japanese Master System), and the pause and reset buttons are
on the console. The Game Gear has its own buttons in the place of the ports, and nothing can be
plugged in. In msemu `msemu-core`'s `input`, `phaser` and `paddle` modules do all of this, and the
app has a setting for each port: Port 1 and Port 2, under the controls.

## Where the facts are from

- **SMS Power!'s development wiki:** "Peripheral Ports" (the ports and their bits, port $3F, the
  Mark III), "Joypad", "Light Phaser", "Paddle" and "3D Glasses". They name no authors. The Paddle
  page has **Enri's schematic** of the paddle, and the Light Phaser page **furrtek's schematic** of
  the phaser.
- **The forum topic "One more time: Paddle control (plus paddle detection, region detection)"** on
  SMS Power!: Maxim's reading of how Out Run 3D finds and reads both kinds of paddle, and what
  others found with a paddle on consoles from outside Japan.
- **raphnet's "DIY SMS/MarkIII paddle controller"** (raphnet.net): a paddle that he built and the
  timing that he measured on Sega's, and a paddle for consoles outside Japan that works with the
  games that look for one.
- **FluBBa's "SMS VDP Test" readme:** how TH latches the H counter.

Sega's own manuals were not opened, and no other emulator's code was read. Each rule's comment in
the code names its source, or says "guess".

## How the console reads them

Port $DC has port A's up, down, left, right, TL and TR in bits 0 to 5, then port B's up and down.
Port $DD has port B's left, right, TL and TR in bits 0 to 3, the reset button in bit 4, the
cartridge's CONT line in bit 5, and the TH lines of ports A and B in bits 6 and 7. A line reads 1
unless something pulls it low.

Port $3F makes TR and TH of each port an input or an output, and sets the level of an output. A line
that is an output reads its own level, except on a Japanese console, where a TH output reads 0
(which is how games tell the region). **The VDP's H counter is latched by TH:** when a write to port $3F takes a TH line from low to high
(FluBBa's readme), or when a Light Phaser's sensor pulls TH low. The Mark III has no port $3F, and ground on the
pin where the others have TH. msemu still acts on writes to port $3F on the Mark III, as on a Japanese
Master System; only the Light Phaser's sensor knows of the ground ([status](../status.md#known-gaps)).

What a device drives can change within a frame, so msemu asks each port's device for its lines at
the cycle of each read.

## The control pad

Up, down, left, right, button 1 on TL and button 2 on TR, each low while pressed. It leaves TH
alone.

**The pause button** is on the Z80's `/NMI`: a press starts it once. **The reset button** is only
bit 4 of port $DD, which games read; the Master System II and the Game Gear have none. The app's
reset (forge-app's `Console::reset`) holds it for 6 frames, a tenth of a second: games read it
about once a frame, some act when it is let go, and a tenth of a second is about the shortest press
of a finger (a guess). Without a reset button, the app turns the console off and on.

## The Light Phaser

The trigger is TL and the light sensor TH; both read 0 while active. The sensor looks at a small
round part of the screen. Games light the screen for a frame when the trigger is pulled and poll
TH: when it is low, the beam is passing the part of the screen that the sensor sees, and they read
the V counter and the H counter, which TH latched when it fell. Only the falling edge latches it, so
on each line a game gets the left edge of the circle, and works out its middle from those.

msemu does this to the dot: a port's sensor pulls TH low from where the beam reaches the first
bright dot of the circle on a line until a while after it has passed the last one, and the H counter
is latched at that first dot. It is looked at when TH is read, before a read of the H counter or a
write to port $3F, and at the end of each frame. The sensor does nothing while TH is an output, nor
on the Mark III.

**In the app** the mouse aims the first port's phaser and its left button pulls the trigger; the
right button pulls it while the phaser points away from the screen. Button 1 of the port's player pulls the trigger too.

### What no document says, and is a guess

| | msemu | Why |
|---|---|---|
| The circle's size | a radius of 8 dots across and 8 rows down | The page only says "a small area". |
| How late the sensor answers | 40 dots, about 7.5 µs | Games take the circle's left edge, so only the latency less the radius moves their shots. With 32 dots there, Gangster Town's screen for a name, which takes the lettered box that is shot, takes the box under the aim edge to edge, to within the H counter's 2 dots. 8 dots less or more shifts it by a box's margin. |
| How long TH stays low after the circle | 160 dots, about 29 µs | furrtek's schematic has a stage named "stretch": a 4.7 nF capacitor that lets go through 3.3 kohm. Our reading of it, with the transistors' voltages assumed. |
| How bright a dot must be | red, green and blue together at least 20 of 45 | White, yellow, cyan and light grey are; a single colour and dark grey are not. The page only says "a solid, reasonably bright colour". |

**The sensor sees the picture as the VDP draws it:** the dots above the beam and left of it are
this frame's, the rest the frame before's (`Vdp::drawing`, through `Bus::screen`). So a game that
lights the screen for one frame finds the gun where that frame is bright.

## The Paddle

The Paddle Control HPD-200 was sold only in Japan: a knob that turns within a range, and two
buttons wired together, which are TL. The knob's position is a byte, 0 all the way anticlockwise and
255 all the way clockwise, sent four bits at a time on up, down, left and right (bit 0 on up). TR
says which four: 0 for the low ones, 1 for the high ones. A clock in the paddle changes them over,
half of the time each, and games find a paddle by that: TR is 0 in about half of 256 reads.

The clock is the gap. Enri's schematic has a 4 MHz crystal on the paddle's chip (315-5243), and
raphnet measured TR at 8 kHz on an HPD-200. msemu changes over every 62.5 µs, 16,000 times a second,
on the paddle's own time, whatever the console's video is (a guess: one measurement, rounded, and
the chip's divider is not documented). At power on it starts with the low four bits (a guess).
raphnet's oscilloscope picture has the high half a little shorter than the low one; msemu has
halves alike, as the page says.

**On a console from outside Japan,** many paddle games look for another paddle, which was never
sold: the console chooses the four bits with TH, an output, low for the low ones and high for the
high ones, and waits until TR follows. With an HPD-200 they read the wrong four bits at times, as
people found with real ones. msemu has that paddle as **Paddle (export)**, from Out Run 3D's code as
Maxim read it and raphnet's paddle that works with those games: its four bits and TR follow TH at
once (a guess: games wait, and nobody knows for how long a real one would take), and it reads its
knob when TH falls, as raphnet found it has to.

Games that came out in Japan only often have no region code in their header, and msemu then starts
them on a Master System II, outside Japan. For the HPD-200, choose a Japanese console, or the export
paddle.

**In the app** the mouse turns the first port's paddle, across the whole picture, and its left
button is the paddle's button. A paddle follows its player's right stick instead while that is
pushed, with the middle at 128. Button 1 is its button too.

## The 3-D glasses

Two shutters of liquid crystal, one for each eye, which close in turn as the game shows each eye's
picture. A game drives them by writing to $FFF8 (or $FFF9 to $FFFB): bit 0 at 1 opens the left
shutter, at 0 the right one. That is RAM too, and nothing shows whether glasses are there. They
plug into the card slot through an adaptor that watches the bus, or into the Japanese Master
System's socket; the Master System II and the Game Gear cannot have them.

msemu keeps what was last written there (`Machine::eye`): at the end of a frame, the eye that its
picture is for. **There are no glasses to drive,** and without them both eyes' pictures are seen in
turn, doubled and flickering. The app's setting "3-D glasses: one eye" shows only the left or the
right eye's pictures, which is a steady picture without depth, at half the rate. It is off by
default, as it is a way to look at a game and not part of the console, and a game that is not for
the glasses can write there too.

## What is not here

- **The Sports Pad.** No page on SMS Power! describes it, and its protocol is known only from
  emulators' code, which is not used. The Paddle page says only that the export paddle's way
  "seems to be similar to how the Sports Pad works".
- **The Handle Controller, the Rapid Fire Unit** and the other devices that SMS Power! lists
  without a page.
- **Two Light Phasers at once** with one mouse: the mouse aims only the first port's.
- **The Game Gear's link port** (`docs/status.md`).
