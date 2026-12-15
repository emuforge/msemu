//! Sega's video display processors: the Master System's 315-5124 (and the Mark III's), the Master
//! System II's 315-5246, and the Game Gear's 315-5378. Our own implementation from public
//! documentation and tests.
//!
//! **What it rests on** is listed in the crate's `README.md`, and `docs/hw/vdp.md` describes the
//! chips; each rule's comment names its source, and says "guess" where none settles it.
//!
//! # The contract with a machine
//!
//! - **Time** is counted in the VDP's input clock since power on: the master clock over 5 (10.738635
//!   MHz on NTSC, 10.640685 MHz on PAL), two per dot, 684 per line of 342 dots. A Z80 runs one
//!   cycle per three of them. This is the same contract as sgemu's `forge-tms9918`. Time 0 is the
//!   start of the picture's first line, where the V counter becomes 0 (see `timing`).
//! - **It runs late:** nothing happens until a port access, [`Vdp::int`] or [`Vdp::run_to`] names a
//!   time. Then it catches up to that exact dot first, drawing whole spans in one go, with the same
//!   result as running dot by dot (a test compares both).
//! - **The picture** is colours as `0x0BGR` with four bits each ([`Picture`]): a Master System
//!   colour's two-bit levels are given as 0, 5, 10 and 15 ([`sms_colour`]), and the Game Gear's four
//!   bits as they are. The machine turns them into RGB.
//! - The sound chip that is inside these VDPs is not here: it is `forge-sn76489` (`Kind::Sega`).
//! - It allocates nothing after [`Vdp::new`], has no threads and no `unsafe`, and its state is plain
//!   data ([`forge_state::Stateful`]).
#![forbid(unsafe_code)]

mod draw;
mod lcd;
mod palette;
mod state;
mod timing;

pub use lcd::{GG_HEIGHT, GG_WIDTH};
pub use palette::{TMS_COLOURS, sms_colour};
pub use timing::h_counter as h_counter_at_dot;

use timing::{DOTS, LATCH_DOT, LINE_DOT, Mode};

/// Which chip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    /// 315-5124: the Mark III and the first Master System.
    #[default]
    Sms1,
    /// 315-5246: the Master System II, with the 224 and 240 line modes.
    Sms2,
    /// 315-5378: the Game Gear, with its 12-bit colours and its 160 x 144 screen.
    GameGear,
}

/// NTSC (262 lines) or PAL (313 lines).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Video {
    /// 59.92 frames a second.
    #[default]
    Ntsc,
    /// 49.70 frames a second.
    Pal,
}

/// Input clocks in a line.
pub const LINE: u64 = 684;

/// Bytes of video memory.
pub const VRAM_SIZE: usize = 0x4000;

/// Dots in a row of the VDP's picture.
pub const WIDTH: usize = 256;

/// The most rows that the VDP's picture can have (the 240-line mode).
pub const MAX_HEIGHT: usize = 240;

/// Registers that can be written: 0 to 10. MacDonald's "Sega Master System VDP documentation",
/// section 3: "There are only 10 registers, values 11 through 15 have no effect when written to"
/// (they are numbered 0 to 10, which is eleven); FluBBa's VDP Test checks that 11 to 15 change
/// nothing.
pub const REGISTERS: usize = 11;

/// A frame's finished picture.
#[derive(Clone, Copy, Debug)]
pub struct Picture<'a> {
    /// Colours as `0x0BGR`, four bits each, a row after another.
    pub pixels: &'a [u16],
    /// Dots in a row.
    pub width: usize,
    /// Rows.
    pub height: usize,
}

/// What was read for one column of tiles (or one character of the text modes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Column {
    /// Mode 4: the four bit planes of the row, already flipped, the first dot in bit 7. TI's modes:
    /// the pattern byte in 0 and the colour byte in 1.
    pub planes: [u8; 4],
    /// Mode 4: bit 0 the sprite palette, bit 1 the priority over sprites.
    pub attr: u8,
}

/// What the picture that [`Vdp::picture`] gives was made as.
pub(crate) const SHOWN_FULL: u8 = 0;
pub(crate) const SHOWN_WINDOW: u8 = 1;
pub(crate) const SHOWN_SHRUNK: u8 = 2;

/// Bit 15 of [`Write::target`] selects CRAM (`0..32`) instead of VRAM (`0..0x4000`).
const TARGET_CRAM: u16 = 0x8000;

/// A queued CPU write to VRAM or CRAM and the VDP clock at which it takes effect.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Write {
    pub time: u64,
    pub target: u16,
    pub value: u16,
}

/// CPU VRAM/CRAM writes waiting for the drawing to reach their times, oldest first.
#[derive(Clone, Debug)]
pub(crate) struct Writes {
    items: [Write; 128],
    head: usize,
    len: usize,
    vram_count: u16,
}

impl Default for Writes {
    fn default() -> Self {
        Self { items: [Write::default(); 128], head: 0, len: 0, vram_count: 0 }
    }
}

impl Writes {
    #[inline(always)]
    fn is_full(&self) -> bool {
        self.len == self.items.len()
    }

    #[inline(always)]
    pub(crate) fn is_empty(&self) -> bool {
        self.head == self.len
    }

    #[inline(always)]
    fn push(&mut self, write: Write) {
        self.items[self.len] = write;
        self.len += 1;
        if write.target & TARGET_CRAM == 0 {
            self.vram_count += 1;
        }
    }

    #[inline(always)]
    fn first(&self) -> Option<Write> {
        (!self.is_empty()).then(|| self.items[self.head])
    }

    #[inline(always)]
    fn pop(&mut self) {
        let w = self.items[self.head];
        if w.target & TARGET_CRAM == 0 {
            self.vram_count -= 1;
        }
        self.head += 1;
        if self.head == self.len {
            self.head = 0;
            self.len = 0;
        }
    }

    pub(crate) fn last_time(&self) -> Option<u64> {
        (!self.is_empty()).then(|| self.items[self.len - 1].time)
    }

    fn last_vram(&self, address: u16) -> Option<u8> {
        if self.vram_count == 0 {
            return None;
        }
        self.items[self.head..self.len]
            .iter()
            .rev()
            .find(|w| w.target == address)
            .map(|w| w.value as u8)
    }

    fn iter(&self) -> impl Iterator<Item = &Write> {
        self.items[self.head..self.len].iter()
    }
}

/// A VDP with its video memory and colour RAM.
#[derive(Clone, Debug)]
pub struct Vdp {
    pub(crate) model: Model,
    pub(crate) video: Video,
    /// A Game Gear in the Master System's mode (a Master System cartridge).
    pub(crate) sms_mode: bool,
    pub(crate) vram: Box<[u8; VRAM_SIZE]>,
    /// The 32 colours, as `0x0BGR`.
    pub(crate) cram: [u16; 32],
    pub(crate) regs: [u8; REGISTERS],
    /// The frame interrupt is pending: `/INT` is low while register 1's IE0 is set.
    pub(crate) frame_int: bool,
    /// The status's frame flag, which can be read a little after the interrupt.
    pub(crate) frame_flag: bool,
    /// The line interrupt is pending.
    pub(crate) line_flag: bool,
    /// The status's sprite overflow flag (TI's fifth sprite flag in TI's modes).
    pub(crate) overflow: bool,
    pub(crate) collision: bool,
    /// The status's low five bits: TI's fifth sprite number.
    pub(crate) fifth_number: u8,
    /// The sprite look-up for the next line found too many: the overflow flag is set at its start.
    pub(crate) overflow_pending: bool,
    /// The sprite number that goes with it (TI's modes).
    pub(crate) pending_number: u8,
    /// The first byte of a control pair has come.
    pub(crate) second: bool,
    pub(crate) address: u16,
    pub(crate) code: u8,
    pub(crate) buffer: u8,
    /// The Game Gear's colour latch.
    pub(crate) cram_latch: u8,
    pub(crate) line_counter: u8,
    pub(crate) h_latch: u8,
    /// The X scroll of this line, latched at the end of the line before.
    pub(crate) scroll_x: u8,
    /// The Y scroll of this frame, latched before its first line.
    pub(crate) scroll_y: u8,
    /// The start of the next dot to draw.
    pub(crate) time: u64,
    /// That dot's line in the frame, 0 the picture's first (from `time`).
    pub(crate) line: u16,
    /// That dot in its line (from `time`).
    pub(crate) dot: u16,
    /// The columns read in this line.
    pub(crate) columns: [Column; 40],
    /// The sprites' dots of this line: a colour 1 to 15, or 0.
    pub(crate) sprites: [u8; WIDTH],
    /// Where two sprites have a dot on this line, a bit for each of the 256.
    pub(crate) hits: [u64; 4],
    /// Whether `sprites` or `hits` has any non-zero entry for the current line (not serialized).
    pub(crate) sprites_dirty: bool,
    /// Queued VRAM/CRAM writes not yet reached by drawing (flushed on save, cleared on load).
    pub(crate) queue: Writes,
    /// The picture being drawn, 256 dots a row.
    pub(crate) drawing: Box<[u16; WIDTH * MAX_HEIGHT]>,
    /// The last finished one, as [`Vdp::picture`] gives it.
    pub(crate) finished: Box<[u16; WIDTH * MAX_HEIGHT]>,
    /// How `finished` was made: [`SHOWN_FULL`], [`SHOWN_WINDOW`] or [`SHOWN_SHRUNK`].
    pub(crate) shown_kind: u8,
    /// The rows of the picture that `finished` was made from.
    pub(crate) shown_active: u16,
    /// The backdrop colour then (the Game Gear's shrunk picture has it above and below).
    pub(crate) shown_backdrop: u16,
    /// Optional runtime toggle to lift per-scanline sprite caps (skipped from savestates).
    pub(crate) no_sprite_limit: bool,
}

impl Vdp {
    /// A VDP at power on, at the first dot of the picture's first line.
    ///
    /// What the registers, the memories and the counters hold at power on is not documented
    /// (MacDonald's documents describe the chip after a BIOS has set it up): zeros, so that the
    /// display is off (guess).
    #[must_use]
    pub fn new(model: Model, video: Video) -> Self {
        let vram = vec![0; VRAM_SIZE].into_boxed_slice().try_into().expect("the length is right");
        let picture = || vec![0; WIDTH * MAX_HEIGHT].into_boxed_slice().try_into().expect("same");
        let gg = model == Model::GameGear;
        Self {
            model,
            video,
            sms_mode: false,
            vram,
            cram: [0; 32],
            regs: [0; REGISTERS],
            frame_int: false,
            frame_flag: false,
            line_flag: false,
            overflow: false,
            collision: false,
            fifth_number: 0,
            overflow_pending: false,
            pending_number: 0,
            second: false,
            address: 0,
            code: 0,
            buffer: 0,
            cram_latch: 0,
            line_counter: 0,
            h_latch: 0,
            scroll_x: 0,
            scroll_y: 0,
            time: 0,
            line: 0,
            dot: 0,
            columns: [Column::default(); 40],
            sprites: [0; WIDTH],
            hits: [0; 4],
            sprites_dirty: false,
            queue: Writes::default(),
            drawing: picture(),
            finished: picture(),
            shown_kind: if gg { SHOWN_WINDOW } else { SHOWN_FULL },
            shown_active: 192,
            shown_backdrop: 0,
            no_sprite_limit: false,
        }
    }

    /// Lifts or restores the VDP's per-scanline sprite limit (8 in Mode 4, 4 in TI modes).
    pub fn set_no_sprite_limit(&mut self, enabled: bool) {
        self.no_sprite_limit = enabled;
    }

    /// Which chip it is.
    #[must_use]
    pub fn model(&self) -> Model {
        self.model
    }

    /// NTSC or PAL.
    #[must_use]
    pub fn video(&self) -> Video {
        self.video
    }

    /// Lines in a frame: 262 on NTSC and 313 on PAL (MacDonald, section 11; SMS Power!'s "Scanline
    /// Counter" page), whatever the height of the picture.
    #[must_use]
    pub fn lines(&self) -> u64 {
        match self.video {
            Video::Ntsc => 262,
            Video::Pal => 313,
        }
    }

    /// Input clocks in a frame.
    #[must_use]
    pub fn frame_length(&self) -> u64 {
        self.lines() * LINE
    }

    /// Puts a Game Gear's VDP in the Master System's mode (`true`) or its own (`false`, as at power
    /// on). The Game Gear chooses by the cartridge (SMS Power!'s "GG VDP" page: "enabled by the
    /// cartridge hardware"), so a machine sets it before it runs. In the Master System's mode the
    /// colours are the Master System's 6-bit ones, written a byte each, and the picture is shrunk to
    /// the screen (`lcd`). Colours already in colour RAM stay as they are (MacDonald, section 5).
    /// It has no effect on the other chips, which are always in that mode.
    pub fn set_sms_mode(&mut self, on: bool) {
        self.sms_mode = on;
    }

    /// Whether the VDP is in the Master System's mode: always on the 315-5124 and 315-5246.
    #[must_use]
    pub fn sms_mode(&self) -> bool {
        self.model != Model::GameGear || self.sms_mode
    }

    /// A Game Gear in its own mode.
    pub(crate) fn gg_mode(&self) -> bool {
        self.model == Model::GameGear && !self.sms_mode
    }

    /// A write to the data port.
    ///
    /// The byte goes to colour RAM with code 3, else to video memory, at the address, which then
    /// counts up and wraps after $3FFF; the byte also becomes the read buffer (MacDonald, section
    /// 3; FluBBa's VDP Test, "VRAM wr set VDPbuffer" and "CRAM wr set VDPbuffer"). It ends a
    /// half-written control pair (section 3).
    ///
    /// Colour RAM: on the Master System, and on the Game Gear in its mode, the byte is colour
    /// `address & 31` (section 5; SMS Power!'s "Palette" page: "CRAM addresses after the first 32
    /// are mirrored"). In the Game Gear's own mode a byte to an even address goes to a latch, and a
    /// byte to an odd address writes the latch and itself as colour `(address >> 1) & 31`, its
    /// low four bits being blue (section 5, and the "Palette" page: "even a non-consecutive one").
    /// Writes during the picture take effect at once ("Palette": "the displayed colours are updated
    /// immediately"). MacDonald's section 15 found some lost on a 315-5246 when written too fast;
    /// that is not done (no document says when).
    pub fn write_data(&mut self, value: u8, at: u64) {
        self.second = false;
        self.buffer = value;
        let write = if self.code == 3 {
            if self.gg_mode() {
                if self.address & 1 == 0 {
                    self.cram_latch = value;
                    None
                } else {
                    let entry = (self.address >> 1) & 31;
                    let colour = (u16::from(value & 0x0F) << 8) | u16::from(self.cram_latch);
                    Some(Write { time: at, target: TARGET_CRAM | entry, value: colour })
                }
            } else {
                let entry = self.address & 31;
                Some(Write { time: at, target: TARGET_CRAM | entry, value: sms_colour(value) })
            }
        } else {
            Some(Write { time: at, target: self.address, value: u16::from(value) })
        };
        self.address = (self.address + 1) & 0x3FFF;
        let Some(write) = write else {
            return;
        };
        if self.queue.is_empty() && write.time <= self.time {
            self.apply_write(write);
            return;
        }
        if self.queue.is_full() {
            self.catch_up(at);
            self.apply_write(write);
            return;
        }
        self.queue.push(write);
    }

    /// A write to the control port.
    ///
    /// Bytes come in pairs (MacDonald, section 3). The first sets the address's low 8 bits at
    /// once (section 3; FluBBa's VDP Test, "1byte wr sets rd adr"). The second sets its high 6 bits
    /// and the code from its top two: code 0 reads the byte at the address into the read buffer and
    /// counts the address up; code 2 also writes the first byte to register `second & 15`, of which
    /// 11 to 15 do nothing (section 3; the VDP Test, "VDP Register mirrors": bits 4 and 5 of the
    /// second byte do nothing). The read is made at once (no document gives a delay for these
    /// chips).
    pub fn write_control(&mut self, value: u8, at: u64) {
        if !self.second {
            self.address = (self.address & 0x3F00) | u16::from(value);
            self.second = true;
            return;
        }
        self.second = false;
        self.address = (u16::from(value & 0x3F) << 8) | (self.address & 0xFF);
        self.code = value >> 6;
        match self.code {
            0 => {
                self.buffer = self.peek_vram(self.address);
                self.address = (self.address + 1) & 0x3FFF;
            }
            2 => {
                let number = usize::from(value & 0x0F);
                let reg_val = self.address as u8;
                if number < REGISTERS && self.regs[number] != reg_val {
                    self.catch_up(at);
                    self.regs[number] = reg_val;
                }
            }
            _ => {}
        }
    }

    /// A read of the data port: the read buffer, after which the VDP reads the byte at the address
    /// into it and counts the address up, whatever the code (MacDonald, section 3; FluBBa's VDP
    /// Test, "Read after code3 wr"). It ends a half-written control pair.
    pub fn read_data(&mut self, at: u64) -> u8 {
        let _ = at;
        self.second = false;
        let value = self.buffer;
        self.buffer = self.peek_vram(self.address);
        self.address = (self.address + 1) & 0x3FFF;
        value
    }

    #[inline(always)]
    fn apply_write(&mut self, write: Write) {
        if write.target & TARGET_CRAM != 0 {
            self.cram[usize::from(write.target & 31)] = write.value;
        } else {
            self.vram[usize::from(write.target)] = write.value as u8;
        }
    }

    #[inline(always)]
    fn peek_vram(&self, address: u16) -> u8 {
        if let Some(val) = self.queue.last_vram(address) {
            return val;
        }
        self.vram[usize::from(address)]
    }

    /// A read of the control port: the status, which clears its flags and the interrupts.
    ///
    /// Bit 7 is the frame flag, 6 the sprite overflow, 5 the collision (MacDonald, section 4). The
    /// read clears them, the line interrupt (section 12) and a half-written control pair (section
    /// 3). The low five bits are "garbage" on the 315-5124 and 315-5246 (section 4); here they are
    /// TI's fifth sprite number, which TI's modes set as the TMS9918A does (guess).
    ///
    /// The frame interrupt goes out 8 input clocks (dots 339 and 1) before the frame flag can be
    /// read (FluBBa's readme: $F3 and $F5). A read between them gets the flag clear and leaves the
    /// interrupt pending (guess).
    pub fn read_status(&mut self, at: u64) -> u8 {
        self.catch_up(at);
        let value = self.status();
        if self.frame_flag {
            self.frame_flag = false;
            self.frame_int = false;
        }
        self.line_flag = false;
        self.overflow = false;
        self.collision = false;
        self.second = false;
        value
    }

    /// The status as a read would see it now, without clearing anything (for debuggers;
    /// [`Vdp::run_to`] first).
    #[must_use]
    pub fn status(&self) -> u8 {
        (u8::from(self.frame_flag) << 7)
            | (u8::from(self.overflow) << 6)
            | (u8::from(self.collision) << 5)
            | self.fifth_number
    }

    /// The V counter at `at`, for the height that the registers select now (`timing::v_counter`).
    /// It changes at the start of a line (FluBBa's readme: at H counter $F4).
    pub fn v_counter(&mut self, at: u64) -> u8 {
        let (_, active) = self.mode();
        let line = (at % self.frame_length() / LINE) as u16;
        timing::v_counter(self.video == Video::Pal, active, line)
    }

    /// The H counter: what was latched last. It does not run by itself: it is latched when TH
    /// changes (MacDonald, section 11; FluBBa's readme, "HCounter keeps value"). 0 before the first
    /// latch (guess).
    pub fn h_counter(&mut self, at: u64) -> u8 {
        let _ = at;
        self.h_latch
    }

    /// Latches the H counter at `at`: the value of the dot that `at` falls in
    /// ([`h_counter_at_dot`]). The machine calls it when a TH line latches: when port $3F takes it
    /// from 0 to 1 (FluBBa's VDP Test readme: "Setting the TH pin to 0 and then 1 will latch", and
    /// its test "HC change on TH 0->1"), or when a Light Phaser pulls it low (SMS Power!'s "Light
    /// Phaser" page).
    pub fn latch_h_counter(&mut self, at: u64) {
        let dot = (at % LINE / 2) as u16;
        self.h_latch = timing::h_counter(dot);
    }

    /// The `/INT` output at `at`: true while it is low (frame or line interrupt).
    ///
    /// It is low while the frame interrupt is pending and register 1's IE0 is set, or the line
    /// interrupt is pending and register 0's IE1 is set; the bits act at once, as switches
    /// (MacDonald, section 12).
    pub fn int(&mut self, at: u64) -> bool {
        self.catch_up(at);
        self.int_now()
    }

    /// `/INT` as the flags are now.
    fn int_now(&self) -> bool {
        (self.frame_int && self.regs[1] & 0x20 != 0) || (self.line_flag && self.regs[0] & 0x10 != 0)
    }

    /// The first time at or after `at` where `/INT` could go low, if nothing is written before.
    /// `u64::MAX` for never.
    #[must_use]
    pub fn next_int(&self, at: u64) -> u64 {
        if self.int_now() {
            return at;
        }
        let frame = self.frame_length();
        let start = self.time - self.time % frame;
        let (_, active) = self.mode();
        let mut best = u64::MAX;
        if self.regs[1] & 0x20 != 0 {
            let mut event = start + u64::from(active) * LINE + 2 * u64::from(LATCH_DOT);
            if event < self.time {
                event += frame;
            }
            best = event + 1;
        }
        if self.regs[0] & 0x10 != 0 {
            let lines = self.lines() as u16;
            let mut line = self.line;
            let mut event = start + u64::from(line) * LINE + 2 * u64::from(LINE_DOT);
            if event < self.time {
                line = (line + 1) % lines;
                event += LINE;
            }
            let mut counter = self.line_counter;
            for _ in 0..3 * lines {
                if event + 1 >= best {
                    break;
                }
                if timing::line_counter_counts(line, lines, active) {
                    if counter == 0 {
                        best = event + 1;
                        break;
                    }
                    counter -= 1;
                } else {
                    counter = self.regs[10];
                }
                line = (line + 1) % lines;
                event += LINE;
            }
        }
        if best == u64::MAX { best } else { best.max(at) }
    }

    /// When the frame now being drawn is finished: the first dot after its last active line.
    #[must_use]
    pub fn frame_end(&self) -> u64 {
        let frame = self.frame_length();
        let (_, active) = self.mode();
        let end = self.time - self.time % frame + u64::from(active) * LINE;
        if self.time < end { end } else { end + frame }
    }

    /// Catches up to `at`: every dot that starts before it is drawn.
    pub fn run_to(&mut self, at: u64) {
        self.catch_up(at);
    }

    /// The last finished picture: what the machine shows. The Master System's is 256 dots wide and
    /// as high as its mode (192, 224 or 240 rows). The Game Gear's is its screen's 160 x 144: the
    /// middle of the picture in its own mode, and the whole picture shrunk in the Master System's
    /// (`lcd`).
    #[must_use]
    pub fn picture(&self) -> Picture<'_> {
        let (width, height) = match self.shown_kind {
            SHOWN_FULL => (WIDTH, usize::from(self.shown_active)),
            _ => (GG_WIDTH, GG_HEIGHT),
        };
        Picture { pixels: &self.finished[..width * height], width, height }
    }

    /// The full 256-pixel-wide active VDP picture (including off-window areas on Game Gear).
    #[must_use]
    pub fn full_picture(&self) -> Picture<'_> {
        let height = usize::from(self.shown_active);
        Picture { pixels: &self.drawing[..WIDTH * height], width: WIDTH, height }
    }

    /// The picture as it is being drawn: 256 dots wide on every chip (the Game Gear's too, not its
    /// window), with as many rows as the mode that is on now has (192, 224 or 240), as
    /// `0x0BGR` colours like [`Vdp::picture`]'s.
    ///
    /// The picture is drawn into one buffer, row by row and dot by dot as the beam goes, so the rows
    /// above the beam and the dots of its row left of it are this frame's, and the rest are the
    /// frame before's (or zeros before the first). Only dots that [`Vdp::run_to`] or an access has
    /// caught up are drawn: a caller that wants the beam at a time catches up to it first. The
    /// dot at `x` of the beam's row is drawn once the time is past dot `23 + x` of the line (the
    /// line's dots counted from the V counter's change, `docs/hw/vdp.md`). Lines outside the
    /// picture (the border) draw nothing. For the Light Phaser, which sees what the beam lights.
    #[must_use]
    pub fn drawing(&self) -> Picture<'_> {
        let (_, active) = self.mode();
        let height = usize::from(active);
        Picture { pixels: &self.drawing[..WIDTH * height], width: WIDTH, height }
    }

    /// The video memory (for debuggers and tests). The CPU's latest writes are in it after
    /// [`Vdp::run_to`] to its time.
    #[must_use]
    pub fn vram(&self) -> &[u8; VRAM_SIZE] {
        &self.vram
    }

    /// The 32 colours of colour RAM as `0x0BGR`: 0 to 15 the background's, 16 to 31 the sprites'.
    #[must_use]
    pub fn cram(&self) -> [u16; 32] {
        let mut out = self.cram;
        for w in self.queue.iter() {
            if w.target & TARGET_CRAM != 0 {
                out[usize::from(w.target & 31)] = w.value;
            }
        }
        out
    }

    /// Registers 0 to 10, as written.
    #[must_use]
    pub fn registers(&self) -> [u8; REGISTERS] {
        self.regs
    }

    /// The address register.
    #[must_use]
    pub fn address(&self) -> u16 {
        self.address
    }

    /// The code register (0 to 3).
    #[must_use]
    pub fn code(&self) -> u8 {
        self.code
    }

    /// The line counter of the line interrupt.
    #[must_use]
    pub fn line_counter(&self) -> u8 {
        self.line_counter
    }

    /// The time that it has caught up to: the start of the next dot to draw.
    #[must_use]
    pub fn time(&self) -> u64 {
        self.time
    }

    /// The mode and the picture's height that the registers select now.
    pub(crate) fn mode(&self) -> (Mode, u16) {
        timing::mode(self.model == Model::Sms1, self.regs[0], self.regs[1])
    }

    /// Draws every dot that starts before `at`, applying queued VRAM/CRAM writes at their times.
    pub(crate) fn catch_up(&mut self, at: u64) {
        while self.time < at {
            while let Some(write) = self.queue.first()
                && write.time <= self.time
            {
                self.queue.pop();
                self.apply_write(write);
            }
            let limit = match self.queue.first() {
                Some(write) if write.time < at => write.time,
                _ => at,
            };
            if self.time < limit {
                let dots = (limit - self.time).div_ceil(2);
                let end = (u64::from(self.dot) + dots).min(u64::from(DOTS)) as u16;
                self.run_span(end);
            }
        }
        while let Some(write) = self.queue.first()
            && write.time <= self.time
        {
            self.queue.pop();
            self.apply_write(write);
        }
    }

    /// Sets `line` and `dot` from `time`.
    pub(crate) fn place(&mut self) {
        let place = self.time % self.frame_length();
        self.line = (place / LINE) as u16;
        self.dot = (place % LINE / 2) as u16;
    }
}
