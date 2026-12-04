# msemu-lab (the compatibility lab)

Runs games without a window and with nobody looking, to find out what they do.
What it finds is published through
[msemu-compatibility](https://github.com/emuforge/msemu-compatibility) and shown
on [emuforge.org](https://emuforge.org/emulators/msemu/compatibility/). The
[harness](https://github.com/emuforge/harness) runs it:

```
./harness library sms SMS-FOLDER GG-FOLDER
./harness sweep msemu --jobs 8
./harness summary msemu
./harness pack msemu
```

```
cargo run --release -p msemu-lab -- help
cargo test -p msemu-lab
```

It is [forge](https://github.com/emuforge/forge)'s lab of stepped consoles
(`forge-sweep`), with what that needs to know of the Master System, Mark III and Game Gear: how a
game is read and which console starts it, the pad's buttons, what the core notes of a cartridge's
mapper, and which Start is a pause button. Every command is forge's. It has no `unsafe`.

## Which games

`games.tsv` has the releases that it runs, of both consoles. **A game is known by what is in it, and
not by its file's name:** by the SHA-1 of its data (`msemu_core::lab::identify`). These cartridges
have no header that a dumper added, so it is the SHA-1 of the whole file. So everyone's results are
about the same releases, and nothing that the
[rules](https://github.com/emuforge/harness/blob/main/guides/rules.md#games) leave out is run or
published. It has hashes and names, and no game data. The names are as in No-Intro's sets, with an
article put first ("The Ninja").

- **Games licensed by Sega that were sold while the consoles were,** in every region, Tec Toy's in
  Brazil among them.
- **The Game Gear's titles have ids that end with `-gg`, and names that end with "(Game Gear)",**
  as many have the same name as a Master System game and are another game.
- Not there: prototypes, betas, demos, unlicensed and aftermarket games, later re-releases (Virtual
  Console, collections, and the games built into the Mega Drive 4 and the Master System Evolution),
  programs and test cartridges.
- A title has one line for each release. Files with the same data are one release, named by all
  their regions; the sets have many such pairs, such as a Mark III and a Japanese Master System
  release.
- To add a release, add its line: `msemu-lab identify FILE` says what identifies it. Check that it
  was licensed and sold at retail when it was new. A title's id and its releases never change once
  they are published.

**Which console** is chosen as the app chooses it by itself: a `.gg` file (or a `.zip` with one) is a
Game Gear game, and any other runs on the console that its header is for (`docs/hw/consoles.md`); NTSC,
and no BIOS. The Game Gear cartridges that the sets have as `.sms` files run as their header says.

## What a run is

Each game runs in a process of its own for 60 of the console's seconds, without saves. Nothing is
pressed until four seconds after the first picture. Then Start and button 1 are pressed in turn. In
the second half it holds right and presses 1 and 2. Start is the Game Gear's Start, and the Master
System's pause button, as on the app's gamepad. **The Master System's and Mark III's pause button is
never pressed,** as a press at any time could leave a game paused: the lab says so to forge
(`StartButton::Pause`), and button 1 is pressed in its turns. The same build does the same each time,
however many jobs there are, except that a run can end early when the machine is far too slow.

| Outcome | What happened |
|---|---|
| `running` | it still ran at the end. The game can still be wrong in many ways, or stay on its first screen |
| `boot-error` | it could not be started: the file is empty, or bigger than any mapper shows |
| `crashed`, `hung` | the emulator failed |

The Z80 never stops itself, so there is no `fatal`. A game that waits for something that never comes
is `running`, even when it does nothing more.

It measures no speed. **How far a game got is a stage, and each one has its evidence:**

| Stage | What shows it |
|---|---|
| `picture` | it showed a picture. That can be wrong, or only a message |
| `responds` | **the controls change the picture.** Every five seconds, the lab goes on from the same state for one second without buttons, and with each of two. The console always does the same, so whatever differs is what the buttons did. It tries left and right first, then up and down, and then button 1 and Start (buttons 1 and 2 on the Master System and Mark III). Only the dots that are not the same in all runs are compared, and forge decides whether that is a proof. Then the run goes on from that state, as if nothing was measured. It can be in a menu |
| `in-game` | the same **with directions**, and an agent or a person saw that it was measured in the game. The lab keeps that picture as `control.jpg` |
| `playable` | **it was run to its end by a movie, and an agent or a person saw that ending.** The lab does not play movies back yet |

What was seen is noted with `./harness vouch msemu FILE --by agent`, before `pack`.

A folder of `--out` (`local/lab`) has a run's record and its pictures, and nothing of the file that
the game was in. `pack` writes what is to be published: the results, at most two small pictures of
each release, and `titles.json` with the titles that the database does not have yet. **Results need
no pictures.**

## What the core found, and whether it runs the same

Each run also leaves forge's `notes.json` in its folder. It is not published, and `pack` leaves it
out:

- `game`: what identifies the game, which the mapper table in `crates/msemu-core/src/cartridge.rs` is
  keyed by too;
- `states`: a hash (FNV-1a, 64 bits) of the console's whole savestate after every second, of the run
  itself and not of the runs that measure the controls. Two sweeps of the same build give the same;
- `loaded` and `found`: what the core noted when the game was loaded and at the end of the run: the
  console, the header's region code, whether the table has the cartridge, and the mapper. When it
  was loaded, that is the table's, Codemasters' for their header, or else Sega's; a first write to
  the ROM can have changed it by the end. A run whose mapper is not Sega's is one to look at
  (`look`).

```
msemu-lab notes --out DIR           # the runs whose mapper is not Sega's: game, run, outcome, notes, name
msemu-lab notes --out DIR --all     # every run
msemu-lab steady GAME... --seconds 30
```

A game whose mapper the first write chose, or that fails with Sega's, goes into the table with what
was seen. `steady` runs each game in the list twice from power on with the same buttons, and once
more from a state saved halfway that is loaded into a console that was just turned on, and compares
the hash of the state at every second, and that the loaded state saves back the same. It says the
first second that differs, and fails when one does.
