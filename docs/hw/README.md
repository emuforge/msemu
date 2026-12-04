# The hardware

A page for each part of the Master System, the Mark III and the Game Gear. Each one says what the part
does, how msemu emulates it, where its facts are from, and what is missing or a guess. The Z80 and the
PSG are forge's (written for sgemu and msemu), and sgemu's pages describe the chips themselves; the
pages here say what is around them on these consoles.

- [The Z80 and what it sees](cpu.md): the memory map, the ports and how they are decoded, interrupts and
  the pause button.
- [Cartridges and mappers](cartridges.md): the file, the header, how a mapper is found, each mapper, and
  the game's saves.
- [The video chip](vdp.md): the 315-5124, 315-5246 and 315-5378.
- [Sound](sound.md): the PSG inside the VDP, the FM unit, port $F2, and how both are mixed.
- [The FM sound chip](fm.md): Yamaha's YM2413.
- [The controllers](controllers.md): the pad, the Light Phaser, the Paddle and the 3-D glasses.
- [The Game Gear](game-gear.md): its ports, its screen in both of its modes, its stereo and its link
  port, and how a Game Gear game is told from its file.
- [The consoles and regions](consoles.md): the six consoles, what differs, how "Auto" chooses, and how
  a game finds its region.
- [Starting without a BIOS](boot.md): what a game finds.
