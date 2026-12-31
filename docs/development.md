# Development

You need the Rust toolchain that `rust-toolchain.toml` names.

```
cargo build --release
cargo test --workspace
tools/check.sh          # everything CI runs; before every push
tools/check.sh clippy   # only one of its parts: format, clippy, tests, bins, licenses or markdown
```

`tools/check.sh` also needs two tools:

```
cargo install --locked cargo-deny
cargo install --locked --git https://github.com/emuforge/forge forge-docs
```

The Z80, the PSG and the app are forge's (`forge-z80`, `forge-sn76489`, `forge-app`), pinned by commit
in `Cargo.toml` and the apps' manifests: a newer forge is a change of that hash. The API's documentation
is not published; `cargo doc --workspace --no-deps --open` builds it.

## Playing

```
cargo build --release
target/release/msemu GAME.zip          # a .sms or .gg file, or a .zip with one in it
target/release/msemu --help            # the options, keys and devices
```

A `.gg` file is a Game Gear game, whatever its header says; otherwise the header's region code says
which console it is for ([the consoles](hw/consoles.md#auto)). The menu's "Console" setting can choose
another, and "Port 1" and "Port 2" under the controls say what is plugged in.

**The libretro / `forge-c` core** (`apps/msemu-libretro`) dual-exports both the libretro API
(`retro_*`) and emuforge's `forge-c` C ABI (`emuforge_*`). The standalone app installs the libretro
library and its `.info` file into a front end's cores folder:

```sh
cargo build --release -p msemu -p msemu-libretro
target/release/msemu --install-libretro DIR
```

**The WebAssembly core** (`apps/msemu-wasm`) builds for `wasm32-unknown-unknown`:

```sh
cargo build --release --target wasm32-unknown-unknown -p msemu-wasm
```

For full multi-platform release packaging (Linux glibc/musl, macOS universal, iOS, Windows,
Android, and WebAssembly), see [Releasing](releasing.md).

## Without a window

`msemu-dev` runs the core alone. It only reads games.

```
target/release/msemu-dev run GAME.zip --frames 3000 --plays   # time, the picture's hash, the mapper and the sound
target/release/msemu-dev shot GAME.zip --at 600,1800 --out g  # pictures as g-600.ppm and g-1800.ppm
target/release/msemu-dev run GAME.zip --console smsj          # as a Japanese Master System, with FM
target/release/msemu-dev run GAME.zip --port1 phaser --aim 128,96 --hold 300-305:1
```

`run` prints the frames a second, the console and mapper that were found, the loudest sample and how
many frames had any sound. `--console` is `sms`, `sms2`, `smsj`, `mark3`, `gg` or `ggj`, and `--pal`
runs on PAL. `--port1` and `--port2` plug in `pad`, `phaser`, `paddle` or `export-paddle`; `--aim`,
`--knob` and `--hold` say where a phaser points, where a paddle is turned and which buttons are held
in which frames. `msemu-dev` with no command lists them all. [Performance](performance.md) says how
the speed in it was measured.

### Comparing two builds

A change for speed must not change what games do. `msemu-dev` has what forge's
[`tools/builds.py`](https://github.com/emuforge/forge/blob/main/tools/builds.py) needs to compare a
build with the one before it, frame by frame, and to time both (the harness's
[optimize playbook](https://github.com/emuforge/harness/blob/main/guides/playbooks/optimize.md)):

- `verify --out FILE`: four hashes for each frame, of the RAM, the picture, the sound and the whole
  state.
- `core --out FILE`: one hash for each frame, of the RAM and the state.
- `reload`: loads states in the middle of a run, into a machine that has run other frames, and fails
  unless what follows is the same.
- `run`: its line of JSON also has `us`, the CPU time of a frame in microseconds, and `ram`, a hash of
  the RAM at the end.

```
python3 ../forge/tools/builds.py cases /tmp/cases.json --games FOLDER --end .zip --every 50 -- --frames 3000 --plays
python3 ../forge/tools/builds.py compare OLD/msemu-dev NEW/msemu-dev /tmp/cases.json --out /tmp/results.jsonl
python3 ../forge/tools/builds.py reload NEW/msemu-dev /tmp/cases.json
python3 ../forge/tools/builds.py times OLD/msemu-dev NEW/msemu-dev /tmp/cases.json --rounds 2
```

A list of cases names games, so it is kept outside of every repository. Add cases with `--console smsj`
for the FM chip and `--pal` for PAL, as `--every` only picks files.

## This documentation

It is the Markdown in `docs/`, and emuforge.org makes the pages. The harness says
[how it is written](https://github.com/emuforge/harness/blob/main/guides/documentation.md).
`forge-docs check .` (or `tools/check.sh markdown`) checks it. Release notes live in
[Releases](releases.md) and are updated on `main` before tagging a stable release
([Releasing](releasing.md)).

## The lab

`msemu-lab` runs games without a window, each in its own process, as forge's lab of stepped consoles
does (`apps/msemu-lab/README.md` says what a run is, and which games it runs). It only reads games, and
runs only those in its `games.tsv`, of the Master System, Mark III and Game Gear.

```
cargo build --release -p msemu-lab
target/release/msemu-lab sweep SMS-FOLDER GG-FOLDER --jobs 8 --out DIR   # each game for 60 of the console's seconds
target/release/msemu-lab summary --out DIR                 # how far they got, failures by cause
target/release/msemu-lab notes --out DIR                   # the cartridges whose mapper is not Sega's
target/release/msemu-lab steady GAME --seconds 30          # the same each time, and from a savestate?
target/release/msemu-lab identify FILE                     # what identifies a game, for games.tsv
```

The harness runs it the same way (`./harness library sms SMS-FOLDER GG-FOLDER`, then
`./harness sweep msemu`, which runs both folders). Every command is forge's (`forge-sweep`), and the
lab says what it needs to know of the consoles. A run's folder has forge's `notes.json` beside its
record: the hash of the state at every second, and the console, header and mapper that the core
found. `notes` reads them out, for the table in `crates/msemu-core/src/cartridge.rs`. The Master
System's pause button is never pressed in a run, as a press could leave the game paused; the Game
Gear's Start is. What identifies a game is `msemu_core::lab::identify`, the SHA-1 of its data, which
the table is keyed by too.

## Test programs

Some tests run public test programs that are not in the repository, from the folder that `SEGA8_TESTS`
names (locally `~/emuforge/sega8-bench/tests/`). Without it, they say "Not run" and pass. Each is fetched
by hand, once, into its own folder:

| Folder | Program | Where, version | License | Hashes |
|---|---|---|---|---|
| `zexall-sms/0.21/` | ZEXDOC and ZEXALL for the Master System (Frank Cringle's exerciser, ported by J.G. Harston, Brett K, Eric R. Quinn, Maxim and others) | <https://github.com/maxim-zhao/zexall-sms>, release `v0.21` (tag `8bfcd2ca594fa95c8dd7be33da64043b706e5480`), `ZEXALL-SMS-0.21.zip`, unpacked | GPL-2.0: run only, never committed | zip SHA-256 `704e39402516fba832b923395c7579b617896e1f00d2f036696342ab4b5fde7c`; SHA-1 `zexdoc.sms` `23e895db089b03d11ea7b448e3f61c4b427279b1`, `zexall.sms` `3cdb58bfe62d5374fd8d7cd3df35c2b4f806924c` |
| `vdptest/1.31/` | FluBBa's SMS VDP Test | <https://www.smspower.org/Homebrew/SMSVDPTest-SMS>, `SMSVDPTest-SMS-1.31.zip`, unpacked | none stated: run only, never committed | zip SHA-256 `6b8f113e54c084d542ae2f87951451724b4dfa85eae95f3b9a5121e6b1bd1179`; SHA-1 `VDPTEST.sms` `1c0eff6a26ce5aab5a89ec55b21e586540d9fc75` |

```
mkdir -p $SEGA8_TESTS/zexall-sms && cd $SEGA8_TESTS/zexall-sms
curl -LO https://github.com/maxim-zhao/zexall-sms/releases/download/v0.21/ZEXALL-SMS-0.21.zip
unzip ZEXALL-SMS-0.21.zip -d 0.21

SEGA8_TESTS=... cargo test --release -p msemu-core --test zexall -- --nocapture   # about 80 s
SEGA8_TESTS=... cargo test --release -p msemu-core --test vdptest                 # a few seconds
```

- `tests/zexall.rs` runs both programs on a Master System to their end, 74 and 88 minutes of the
  console's time, and reads what they write as text to the cartridge's RAM (its battery). Every one of
  their 79 CRCs is the one recorded on a Master System, and the flags after `SCF` and `CCF` are the same
  every time. In a debug build they would take too long and say "Not run".
- `tests/vdptest.rs` drives the VDP Test with the pad and reads its result pages from the picture.
  `docs/hw/vdp.md`, "Testing on the whole machine", says what it finds, and the test lists the rows that
  do not pass yet, with the reason for each.

The ZEXALL programs print in the TMS9918's text mode when Down is held as they start (their README);
on the Master System and the Master System II that page looks right too (looked at by eye).

Other test cartridges that were looked at and not used: sverx's SMS Test Suite (no license; its tests
are for eyes and ears), maxim-zhao's sdsc-console-tester (no license; it tests a debug console, not a
chip). No public test cartridge with a license was found for the YM2413 or the SN76489 alone.
