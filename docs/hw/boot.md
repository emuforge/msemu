# Starting without a BIOS

The Master System outside Japan and later Game Gears have a BIOS: a program in the console that shows
a logo, checks the cartridge's header and starts it. msemu never uses one. It starts the cartridge
itself, as the Mark III, the Japanese Master System and the first Game Gears do, which have no BIOS
(SMS Power!'s "BIOS" page).

## What a game finds

What the BIOS leaves behind is documented only in part. msemu leaves this:

| | Value | Source |
|---|---|---|
| Port $3E | $AB: the cartridge slot, the RAM and the I/O chip on; the card, expansion and BIOS off | The BIOS starts "the first slot with valid data" with the others off (SMS Power!'s "Port3E"). Bits 1 and 0 are unknown, and are 1 (guess). |
| RAM at $C000 | the same $AB | The BIOS leaves its last port $3E value there, and games read it to find the FM unit (Charles MacDonald's Master System technical notes, section 6). |
| The rest of RAM | 0 | No document says (guess). |
| The Z80 | as at power on: it starts at $0000 | `forge-z80`. Games set their own stack pointer. |
| The VDP and the sound chip | as at power on | Games set their own registers. |
| The mapper | banks 0, 1 and 2 | The 315-5235's documented power-on values ("Mappers"). |

Anything else that a BIOS leaves, such as the VDP's registers or what is in its video memory, is
not known from the documents, and is not done.
