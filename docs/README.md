# msemu

A Master System, Mark III and Game Gear emulator core in Rust, part of [emuforge](https://emuforge.org).
These pages are for people who build it and work on it, and for those who want to know how these
consoles work.

**About msemu**

- [Status](status.md): what works today
- [Features](features.md): the base and the console's hardware, and what is there
- [How it was made](how-it-was-made.md): how agents and a person wrote it from public documents, tests and
  what games do, and what that can show
- [Development](development.md): how to build, check and test it

**How it works**

- [Architecture](architecture.md): its parts, their clocks, how a frame goes, how the parts talk to each
  other, and what runs late
- [Performance](performance.md): how the core is kept cheap, and how fast it is
- [The hardware](hw/README.md): a page for each part of the consoles
  - [The Z80 and what it sees](hw/cpu.md), and [cartridges and mappers](hw/cartridges.md)
  - [The video chip](hw/vdp.md)
  - [Sound](hw/sound.md), with [the FM sound chip](hw/fm.md)
  - [The controllers](hw/controllers.md)
  - [The Game Gear](hw/game-gear.md), and [the consoles and regions](hw/consoles.md)
  - [Starting without a BIOS](hw/boot.md)
