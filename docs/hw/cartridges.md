# Cartridges and mappers

A cartridge holds the game's ROM, and on most boards a mapper: a chip that shows a part of a ROM that
is larger than the Z80's 48 KB of cartridge space. Some boards also have RAM, often with a battery
for the game's saves. In msemu `crates/msemu-core/src/cartridge.rs` does all of this.

## Where the facts are from

- **SMS Power!'s development wiki:** "Mappers" (Sega's, Codemasters', the Korean boards, the MSX-style
  boards and Janggun's), "ROM Header" and "Codemasters Header". They name no authors.
- **Charles MacDonald's Master System technical notes,** section 2: the memory map.

No other emulator's code, and no list of boards for each game from another emulator, was used.

## The file

A game is a `.sms` or `.gg` file of its ROM, or a `.zip` with one in it. The file is the ROM as it is:
nothing is taken off, as these dumps have no header that a copier added. It can be up to 4 MB, the most
that any mapper here shows. A ROM whose size is not a power of two reads $FF above its end (a guess: the
bus's pull-ups). What names the game, in the lab and in results, is the SHA-1 of the whole file
(`msemu_core::lab::identify`).

## The header

Most cartridges have Sega's header: "TMR SEGA" at $7FF0, or at $3FF0 or $1FF0 in small ROMs, and in
its last byte a region code in the high four bits ("ROM Header"):

| Code | For |
|---|---|
| 3 | the Japanese Master System (and the Mark III) |
| 4 | the Master System outside Japan |
| 5 | the Japanese Game Gear |
| 6 | the Game Gear outside Japan |
| 7 | the Game Gear everywhere |

msemu reads only the region code, to choose a console when the setting is "Auto" ([the
consoles](consoles.md#auto)). The checksum and the size code are for the BIOS, which is never used, so
they are not checked. Many cartridges, above all those from Japan only, have no header or no region
code.

## How a mapper is found

**A cartridge does not say which mapper it has.** msemu decides in this order:

1. **Our own table** (`BOARDS`), by the SHA-1 of the cartridge's data. It is made from what games do in
   our lab, never from another emulator's lists. **It is empty for now.**
2. **Codemasters' header,** when it is there: at $7FE0 the number of 16 KB banks (8 to 32 here), and at
   $7FE6 a checksum whose complement is at $7FE8, so that the two add up to $10000 ("Codemasters
   Header"). Then the board is Codemasters'.
3. **Otherwise Sega's,** until the game's first write to its ROM says otherwise. Sega's mapper is written
   at $FFFC to $FFFF, in the RAM's space, so a game with it never writes to its ROM. A first write to
   $0000-$0003 makes the board MSX-style, to $4000 or $8000 Codemasters', and to $A000 Korean. The
   mapper then starts again at its power-on banks. A write to $FFFC-$FFFF first settles Sega's for good.

That order is our heuristic, not something the hardware does. The lab's `boards` command lists the runs
whose mapper is not Sega's, for the table ([Development](../development.md)).

## The mappers

### Sega's

The 315-5208, 315-5235 and 315-5365. $FFFD, $FFFE and $FFFF choose the 16 KB banks of slots 0, 1 and 2
($0000, $4000 and $8000), and $FFFC controls the RAM. **The first 1 KB is always bank 0's,** so that
the Z80's vectors stay where they are.

| $FFFC bit | What |
|---|---|
| 3 | the cartridge's RAM in slot 2, in the place of the ROM |
| 2 | which 16 KB bank of that RAM |
| 1, 0 | a shift that is added to every bank number: 0, $18, $10 or $08 |

At power on the banks are 0, 1 and 2, as the 315-5235 has them; the page says that the others are
"thought to be undefined", and msemu takes the same. The page also gives $FFFC's bit 4 (the cartridge's
RAM over the console's) and bit 7 (writes to the ROM): msemu does neither.

### Codemasters'

A write anywhere in a slot chooses that slot's 16 KB bank (its low 7 bits). A bank written to slot 1
with bit 7 set puts 8 KB of RAM at $A000 to $BFFF. At power on the banks are 0, 1 and 0.

### Korean

Slots 0 and 1 are banks 0 and 1, and a write to $A000 chooses slot 2's 16 KB bank. At power on it is
bank 2.

### MSX-style and Nemesis

Four windows of 8 KB: $0000-$3FFF is fixed, and writes to $0000, $0001, $0002 and $0003 choose the 8 KB
banks at $8000, $A000, $4000 and $6000. At power on they are 0, 1, 2 and 3 (a guess). The Nemesis board
is the same, with the last 8 KB bank at $0000.

### Janggun's

8 KB banks at $4000, $6000, $8000 and $A000, chosen by writes there; bit 6 of such a bank reverses the
order of the bits of every byte that is read from it. $FFFE and $FFFF choose 16 KB banks: $FFFE the
pair at $4000 and $6000, and $FFFF the pair at $8000 and $A000. $0000-$3FFF is fixed.

**The Nemesis and Janggun boards are only found through the table,** which is empty, so no cartridge
gets them yet.

## An example: changing a bank

A game with Sega's mapper wants its level data from bank 5 in slot 2:

1. **It writes 5 to $FFFF.** The byte goes to the RAM, at $DFFF, and to the cartridge. Its mapper sets
   slot 2 to bank 5, and works out once where each 8 KB of $8000-$BFFF now reads from.
2. **It reads $8123.** The bus sees an address below $C000 and asks the cartridge, which gives byte
   $0123 of bank 5: byte $14123 of the ROM.
3. **It reads $FFFF** to find which bank it set. That is the RAM's byte, 5.

## The game's saves

**The cartridge's RAM** is 32 KB here, the most that Sega's mapper has (two banks of 16 KB). Codemasters'
uses 8 KB of it. msemu keeps it as the game's save only once the game has used it: once it turned the
RAM on with $FFFC's bit 3, or wrote to Codemasters' RAM. The app writes the whole 32 KB to its save file,
and puts it back when the game is loaded again.

**Savestates** keep the mapper that was found, whether it is still a guess, the registers and the RAM, in
a section `CART`. The ROM is not in them.

## What is not here

- **The table of boards** is empty: every cartridge's mapper comes from its header or its first write.
- **The 4 PAK and the newer Korean boards with many games** are not described in what was read.
- **Sega's $FFFC bits 4 and 7** (above).
- **The card slot** of the first Master System and the Mark III. A card's dump is loaded as a
  cartridge.
- **A file with a copier's header** is read as it is, and the header is taken for part of the ROM.
