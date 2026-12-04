# Development

You need the Rust toolchain that `rust-toolchain.toml` names.

```
cargo build --release
cargo test --workspace
tools/check.sh          # everything CI runs; before every push
tools/check.sh clippy   # only one of its parts: format, clippy, tests, licenses or markdown
```

`tools/check.sh` also needs two tools:

```
cargo install --locked cargo-deny
cargo install --locked --git https://github.com/emuforge/forge forge-docs
```

## Playing

```
cargo build --release
target/release/msemu GAME.zip          # a .sms or .gg file, or a .zip with one in it
```

A `.gg` file is a Game Gear game, whatever its header says; otherwise the header's region code says
which console it is for. The menu's "Console" setting can choose another.

## Without a window

`msemu-dev` runs the core alone. It only reads games.

```
target/release/msemu-dev run GAME.zip --frames 3000 --plays   # time, the picture's hash, the mapper and the sound
target/release/msemu-dev shot GAME.zip --at 600,1800 --out g  # pictures as g-600.ppm and g-1800.ppm
target/release/msemu-dev run GAME.zip --console smsj          # as a Japanese Master System, with FM
```

`run` prints the console and mapper that were found, the loudest sample and how many frames had any
sound. The chips that sgemu has are in its repository beside this one (`../sgemu`), as path
dependencies, for now.

## This documentation

It is the Markdown in `docs/`, and emuforge.org makes the pages. The harness says
[how it is written](https://github.com/emuforge/harness/blob/main/guides/documentation.md).
