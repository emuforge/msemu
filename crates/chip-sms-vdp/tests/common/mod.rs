//! A CPU that writes to the VDP with its own clock, for the tests.
#![allow(dead_code)]

use chip_sms_vdp::{LINE, Model, Vdp, Video};

/// Input clocks between two accesses: an OUT instruction's 11 Z80 cycles is 33.
pub const STEP: u64 = 36;

/// The tables that most mode 4 tests use: names at $3800, sprites at $3F00, sprite tiles from
/// $2000 (tile 256).
pub const NAMES: u16 = 0x3800;
pub const SPRITES: u16 = 0x3F00;
pub const SPRITE_TILES: u16 = 0x2000;

pub struct Rig {
    pub vdp: Vdp,
    pub t: u64,
}

impl Rig {
    /// A VDP with the display off.
    pub fn new(model: Model, video: Video) -> Self {
        Rig { vdp: Vdp::new(model, video), t: 0 }
    }

    /// Mode 4 with 192 lines, the tables above, the sprite list ended at sprite 0, all of memory and
    /// colour RAM 0 but for background colour `i` = `i` and sprite colour `i` = `16 + i` (as
    /// Master System bytes, so that each colour can be told apart), and the display on.
    pub fn mode4(model: Model, video: Video) -> Self {
        Rig::mode4_on(Vdp::new(model, video))
    }

    /// The same on a VDP that has been made already (a Game Gear in the Master System's mode).
    pub fn mode4_on(vdp: Vdp) -> Self {
        let mut rig = Rig { vdp, t: 0 };
        for (r, v) in [(0, 0x06), (2, 0xFF), (3, 0xFF), (4, 0xFF), (5, 0xFF), (6, 0xFF), (7, 0)] {
            rig.reg(r, v);
        }
        let colours: Vec<u8> = (0..32).map(|i| if i == 0 { 0 } else { i as u8 + 0x20 }).collect();
        if !rig.vdp.sms_mode() {
            // The same colours as 12-bit words, in the Game Gear's own mode.
            let words: Vec<u8> = colours.iter().flat_map(|&c| colour(c).to_le_bytes()).collect();
            rig.cram(0, &words);
        } else {
            rig.cram(0, &colours);
        }
        rig.write(SPRITES, &[0xD0]);
        rig.reg(1, 0x40);
        rig
    }

    pub fn control(&mut self, value: u8) {
        self.vdp.write_control(value, self.t);
        self.t += STEP;
    }

    pub fn reg(&mut self, number: u8, value: u8) {
        self.control(value);
        self.control(0x80 | number);
    }

    pub fn write(&mut self, address: u16, bytes: &[u8]) {
        self.control(address as u8);
        self.control(0x40 | (address >> 8) as u8);
        for &b in bytes {
            self.vdp.write_data(b, self.t);
            self.t += STEP;
        }
    }

    pub fn cram(&mut self, address: u16, bytes: &[u8]) {
        self.control(address as u8);
        self.control(0xC0 | (address >> 8) as u8);
        for &b in bytes {
            self.vdp.write_data(b, self.t);
            self.t += STEP;
        }
    }

    pub fn read(&mut self, address: u16, n: usize) -> Vec<u8> {
        self.control(address as u8);
        self.control((address >> 8) as u8 & 0x3F);
        (0..n)
            .map(|_| {
                let b = self.vdp.read_data(self.t);
                self.t += STEP;
                b
            })
            .collect()
    }

    pub fn status(&mut self) -> u8 {
        let s = self.vdp.read_status(self.t);
        self.t += STEP;
        s
    }

    /// Runs to the end of the first frame whose picture starts at or after now, and gives the
    /// picture. The clock is then at that end.
    pub fn frame(&mut self) -> Vec<u16> {
        let start = self.t.next_multiple_of(self.vdp.frame_length());
        self.vdp.run_to(start);
        let end = self.vdp.frame_end();
        self.vdp.run_to(end);
        self.t = end;
        self.vdp.picture().pixels.to_vec()
    }

    /// The start of line `line` of the frame that is being drawn now (or the next, once it is past).
    pub fn line_start(&mut self, line: u64) -> u64 {
        let frame = self.vdp.frame_length();
        let at = self.t - self.t % frame + line * LINE;
        if at < self.t { at + frame } else { at }
    }
}

/// A Master System colour byte as the picture gives it.
pub fn colour(byte: u8) -> u16 {
    chip_sms_vdp::sms_colour(byte)
}

/// Background colour `i` of `Rig::mode4`.
pub fn bg(i: u8) -> u16 {
    if i == 0 { 0 } else { colour(i + 0x20) }
}

/// Sprite colour `i` of `Rig::mode4`.
pub fn sp(i: u8) -> u16 {
    colour(16 + i + 0x20)
}

/// The dot at `x`, `y` of the VDP's 256-dot picture; for the Game Gear's 160 x 144 window, the
/// window's dot that shows it (only inside the window).
pub fn px(picture: &[u16], x: usize, y: usize) -> u16 {
    if picture.len() == 160 * 144 {
        assert!((48..208).contains(&x) && (24..168).contains(&y), "outside the window");
        picture[(y - 24) * 160 + x - 48]
    } else {
        picture[y * 256 + x]
    }
}

pub fn row(picture: &[u16], y: usize) -> &[u16] {
    &picture[y * 256..(y + 1) * 256]
}

/// A tile of one colour `c` (0 to 15) on every dot: its 32 bytes.
pub fn solid(c: u8) -> [u8; 32] {
    let mut t = [0u8; 32];
    for r in 0..8 {
        for p in 0..4 {
            t[r * 4 + p] = if c >> p & 1 != 0 { 0xFF } else { 0 };
        }
    }
    t
}

/// A tile whose row has colour `c` on the dots of `mask` and 0 elsewhere, on every row.
pub fn pattern(c: u8, mask: u8) -> [u8; 32] {
    let mut t = [0u8; 32];
    for r in 0..8 {
        for p in 0..4 {
            t[r * 4 + p] = if c >> p & 1 != 0 { mask } else { 0 };
        }
    }
    t
}
