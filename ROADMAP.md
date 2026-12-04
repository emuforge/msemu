# Roadmap

Where msemu is going, in order. `docs/status.md` says where it is.

1. **The first full sweep, and its results.** The lab runs every licensed game in `games.tsv`, of the
   Master System, the Mark III and the Game Gear. What stops games is fixed, and the boards that the
   first write to the ROM does not find go into the table of boards, with what was seen. The results
   are published to the compatibility database when the owner says so.
2. **The launch:** the repository and its builds public, the app tested as a player sees it, with a
   gamepad, and the C API, `--core` and the libretro core tried with the published binary.
3. **The FM chip's rhythm instruments,** when a source of their values that fits the rules for code
   written from scratch is found. Until then the rhythm sounds are silent.
4. **The Sports Pad,** when its protocol is documented somewhere that can be used.
5. **The Game Gear's link,** two Game Gears joined by a cable, when the link port's registers are
   documented.
6. **A speed standard:** a fixed piece of work, its settings, the kind of machine and limits, in this
   repository, which one command runs without anybody there and which says pass or fail.
7. **The app measured in use,** in each mode, from the core to the screen: the picture shown, the sound
   played, the input read and the time it rests.

It is complete when it keeps all of
[the commandments](https://github.com/emuforge/harness/blob/main/guides/commandments.md).
`docs/status.md` lists those it does not keep yet.
