# Savestates

msemu supports full-machine savestates at any frame boundary (and mid-line in unit tests), exposed
through `Machine::save_state` and `Machine::load_state` (`crates/msemu-core/src/lib.rs`). The
standalone app provides ten slots per game (`F2` save, `F4` load, `F6`/`F7` select slot) with
thumbnail pictures and `--state N|FILE` startup support.

## File wrapper and compression

Standalone slot files (`states/<game id>/slotN.state`) are wrapped by `forge_state::pack` and
unpacked by `forge_state::unpack`:

- **Magic:** 8-byte prefix `EMUFORG\x01`.
- **Header section:** `FILE` (version 1) containing the emulator name (`"msemu"`), the game's
  SHA-1 ID string, and a 64-bit FNV-1a checksum of the raw core state payload.
- **Payload:** uncompressed little-endian, unpadded `forge-state` byte stream produced directly by
  `Machine::save_state` (fast for repeated slot saves and future rewind buffers; typical Master
  System/Game Gear states are a few tens of kilobytes).

Raw core bytes passed directly through libretro or `forge-c` omit the `EMUFORG\x01` / `FILE`
wrapper and start directly at the `MSCO` section.

## Ordered `forge-state` sections

Every section starts with a 4-byte ASCII tag, a 32-bit little-endian version, and a 32-bit byte
length. `Machine::state` writes and reads nested sections in a fixed order:

| Order | Nesting | Tag | Current version | Owning crate | Contents |
|---|---|---|---|---|---|
| 1 | root | `MSCO` | 1 | `msemu-core` | Top-level machine container wrapping CPU, bus, and `start_held` edge latch |
| 2 | inside `MSCO` | `Z80 ` | 1 | `forge-z80` | All Z80 main/alternate/index registers, `PC`, `SP`, `I`, `R`, `MEMPTR`, `IFF1`/`IFF2`, interrupt mode, `halted`, pending NMI/EI state, and cycle counter |
| 3 | inside `MSCO` | `MSBS` | 2 (reads 1) | `msemu-core` | 8 KiB console RAM, nested `CART`/`SVDP`/`SN76`/optional `OPLL`, `has_fm` flag, I/O control port `$3F`, memory control `$3E`, audio control `$F2`, Game Gear link ports `$01`..`$05`; v2 adds Light Phaser `sensed` cycle, export paddle `sampled` bytes, and 3-D `glasses` eye latch |
| 4 | inside `MSBS` | `CART` | 1 | `msemu-core` | Active `Mapper` variant, `guessed` flag, mapper bank registers, battery-backed cartridge RAM, and `ram_used` flag; rebuilds fast bank map on load |
| 5 | inside `MSBS` | `SVDP` | 1 | `chip-sms-vdp` | VDP `Model` and `Video` standard check, `sms_mode`, 16 KiB VRAM, CRAM, VDP registers, interrupt/status flags, sprite overflow/collision latches, address/code/read buffer, CRAM latch, line counter, H-latch, scroll latches, VDP clock `time`, active scanline tile/sprite pipeline state, drawing framebuffer, and shown-picture metadata; rebuilds shown view on load |
| 6 | inside `MSBS` | `SN76` | 1 | `forge-sn76489` | PSG chip kind, tone/noise counters, volumes, LFSR state, stereo panning register (`$06`), latched channel, and sample clock |
| 7 | inside `MSBS` (optional) | `OPLL` | 1 | `forge-ym2413` | Present only when `has_fm` is true (YM2413 enabled): FM register file, 9 channel/operator phase and envelope generators, rhythm LFSR, AM/PM LFOs, and cycle counter |

Not stored in a savestate: which host gamepads or pointing devices are currently plugged in, menu
post-processing extras (LCD frame-blending history, 3-D stereoscopic eye buffers, NTSC filter
state), FM/PSG mix volume percentages, and the sprite-limit override. On a successful load,
`apps/msemu` clears LCD frame-blending and 3-D eye compositing buffers so stale frames from before
the load do not bleed into the restored picture.

## Save and load protocol

### Saving

1. `Machine::save_state` creates a `StateIo::save()` stream and serializes `MSCO` and all nested
   sections in order.
2. In standalone mode, `forge-app` wraps the bytes with `forge_state::pack("msemu", game_id, &raw)`
   and saves the slot thumbnail (`slotN.bmp`).

### Loading

1. In standalone mode, `forge_state::unpack` verifies the `EMUFORG\x01` magic, emulator name,
   game ID, and FNV-1a checksum before touching the core.
2. `Machine::load_state` validates section framing with `forge_state::check(state)` and verifies
   that the root section tag is `MSCO`.
3. Deserialization runs into a cloned `Machine` (`let mut loaded = self.clone()`). Inside `SVDP`,
   loading verifies that the saved VDP model and NTSC/PAL standard match the running machine and
   checks internal range invariants (`Vdp::is_sane`).
4. If any section fails (truncated bytes, mismatched tag, unsupported newer version, wrong VDP
   model/standard, or invalid values), `load_state` returns an error and leaves the live machine
   completely untouched.
5. On success, `*self = loaded`, the cartridge bank table and VDP shown-picture view are rebuilt,
   and `apps/msemu` resets transient post-processing buffers.

## Versioning and layout-test rules

- **Backward-compatible sections:** Adding a new field appends it to the end of its section under
  an incremented version number while keeping read support for earlier versions (for example,
  `MSBS` v2 reads v1 states by defaulting `sensed = 0`, `sampled = ports.knob`, and
  `glasses = None`).
- **Layout-pinning tests:** `StateIo::probe()` records the exact field shape of serialized sections.
  Tests in the workspace lock down these layouts so unversioned drift fails CI:
  - `msemu_core::tests::the_bus_s_state_is_version_2_and_ends_with_the_ports_and_the_glasses`
    (`crates/msemu-core/src/lib.rs`)
  - `the_layout_of_a_state_is_the_one_of_its_version` (`crates/chip-sms-vdp/tests/state.rs`)
  - `msemu-dev reload` verifies that loading savestates mid-run into a machine that has advanced
    past them produces identical RAM, picture, sound, and state hashes on subsequent frames.

## Limitations

- **Hardware configuration must match:** A savestate records the VDP model (315-5124, 315-5246, or
  315-5378), video standard (NTSC or PAL), and whether the YM2413 FM unit is present. Loading a
  state saved under a different console model, region, or FM setting fails cleanly without mutating
  the running game.
- **Cartridge RAM is included in `CART`:** Loading a savestate restores the cartridge's battery-backed
  RAM to the state it had when the savestate was saved (standard console behavior for stepped
  cartridge cores).
