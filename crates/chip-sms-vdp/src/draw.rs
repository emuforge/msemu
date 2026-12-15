//! Drawing: what happens in a line, done a span of dots at a time.
//!
//! Nothing that the CPU can change changes inside one catch-up, so the reads of a span's columns
//! can be made before its pixels are drawn, and each event of the line is done at its dot between
//! two spans. The result is the same as going dot by dot (a test runs both and compares).
//!
//! **Where the reads are in the line** is not documented for these chips (MacDonald's "Sega Master
//! System VDP documentation", section 11: "I don't have information about where events occur
//! within a single scanline"; FluBBa's readme: "NameTable base is not latched, it's updated through
//! out the scanline"). Here a column of tiles is read 8 dots before its first dot shows, so that a
//! write to the name table, the tiles or register 2 in the middle of a line changes the columns
//! that come after it (guess for the exact dot). The colours are looked up as each dot is drawn,
//! so a colour or backdrop change shows from the dot it is made on.

use crate::timing::{
    self, COLLISION_DELAY, DOTS, FIRST_PIXEL, FLAG_DOT, LATCH_DOT, LINE_DOT, Mode, SPRITE_DOT,
};
use crate::{
    Column, Model, SHOWN_FULL, SHOWN_SHRUNK, SHOWN_WINDOW, TMS_COLOURS, Vdp, Video, WIDTH, lcd,
    sms_colour,
};

/// The end of the sprite table in TI's modes, and in mode 4's 192 lines: a vertical position of
/// 208 (TI data manual, section 2.4.5; MacDonald, section 10: "only works in the 192-line display
/// mode").
const END_OF_SPRITES: u8 = 0xD0;

impl Vdp {
    /// Draws the dots of this line from `dot` up to `end` (at most the line's end), doing the
    /// line's events at their dots.
    pub(crate) fn run_span(&mut self, end: u16) {
        let mut from = self.dot;
        for event in [FLAG_DOT, SPRITE_DOT, LATCH_DOT, LINE_DOT] {
            if (from..end).contains(&event) {
                self.bulk(from, event);
                self.event(event);
                from = event;
            }
        }
        self.bulk(from, end);
        self.time += 2 * u64::from(end - self.dot);
        self.dot = end;
        if end == DOTS {
            self.line_end();
        }
    }

    /// After the last dot of a line: the picture is finished after its last line.
    fn line_end(&mut self) {
        let (_, active) = self.mode();
        if self.line + 1 == active {
            self.finish(active);
        }
        self.dot = 0;
        self.line = (self.line + 1) % self.lines() as u16;
    }

    /// The event at `dot` (see `timing`).
    fn event(&mut self, dot: u16) {
        let (mode, active) = self.mode();
        match dot {
            FLAG_DOT => {
                // The frame flag can be read from H counter $F5 (FluBBa's readme), the line after
                // the frame interrupt.
                if self.frame_int {
                    self.frame_flag = true;
                }
                // The overflow flag is set at $F5 too (FluBBa's readme: "OVR flag is set at
                // HClock -15 (HCount 0xF5)"), at the start of the line that has too many sprites
                // (guess for which line: the readme only says "the correct scanline (more or
                // less)"). In TI's modes the fifth sprite flag and its number are not set while
                // the frame flag is (TI data manual, section 2.3.3), as on the TMS9918A.
                if self.overflow_pending {
                    self.overflow_pending = false;
                    if mode == Mode::Mode4 {
                        self.overflow = true;
                    } else if !self.overflow && !self.frame_flag {
                        self.fifth_number = self.pending_number;
                        self.overflow = true;
                    }
                }
            }
            SPRITE_DOT => self.look_up_sprites(),
            LATCH_DOT => {
                // The frame interrupt: MacDonald, section 12, puts it on line $C1 ($E1, $F1 for
                // 224 and 240 lines), and section 4 on "the first line after the end of the active
                // display". FluBBa measured it at H counter $F3, just before the V counter changes
                // to $C1: so at the end of the first line after the picture.
                if self.line == active {
                    self.frame_int = true;
                }
                // The X scroll of the next line (FluBBa's readme), with the top two rows' lock:
                // register 0's bit 6 fixes the scroll at 0 for lines 0 to 15 (MacDonald, section 9).
                // That the lock is looked at here too is a guess.
                let lines = self.lines() as u16;
                let next = (self.line + 1) % lines;
                self.scroll_x =
                    if self.regs[0] & 0x40 != 0 && next < 16 { 0 } else { self.regs[8] };
                // The Y scroll "cannot be changed during the active display period" (MacDonald,
                // section 9) and "is only read once - before the Tilemap is drawn" (SMS Power!'s
                // "Tilemap" page).
                if self.line == lines - 1 {
                    self.scroll_y = self.regs[9];
                }
            }
            LINE_DOT => {
                // The line counter (MacDonald, section 12): counted down before the picture's
                // lines and the one after, and loaded from register 10 before the others
                // (`timing::line_counter_counts`); when it passes 0 it is loaded again and the line
                // interrupt is pending. FluBBa's readme puts the line interrupt at H counter $F3,
                // one Z80 cycle after the frame's.
                if timing::line_counter_counts(self.line, self.lines() as u16, active) {
                    if self.line_counter == 0 {
                        self.line_counter = self.regs[10];
                        self.line_flag = true;
                    } else {
                        self.line_counter -= 1;
                    }
                } else {
                    self.line_counter = self.regs[10];
                }
            }
            _ => {}
        }
    }

    /// The reads and dots from `a` up to `b`, all in this line and between its events.
    fn bulk(&mut self, a: u16, b: u16) {
        if a >= b {
            return;
        }
        let (mode, active) = self.mode();
        let shown = self.regs[1] & 0x40 != 0;
        let picture = self.line < active;
        if picture && shown {
            self.fetch(a, b, mode, active);
        }
        // A collision is flagged `COLLISION_DELAY` dots after its dot is drawn (FluBBa's VDP Test,
        // "Spr col correct HC"), not while the display is off ("No disp, no spr col"), but also on
        // the lines of the border ("Offscreen Y, col": "sprites that are colliding and offscreen
        // in top/bottom border still set the collision flag"). Only the 256 dots of a line are
        // looked at ("Offscreen X, no col"). That the display and the mode are looked at when the
        // flag is set, and not when the dot is drawn, is a guess.
        let seen = FIRST_PIXEL + COLLISION_DELAY;
        let (c0, c1) = (a.max(seen), b.min(seen + WIDTH as u16));
        if c0 < c1
            && shown
            && !mode.is_text()
            && any_hit(&self.hits, usize::from(c0 - seen), usize::from(c1 - seen))
        {
            self.collision = true;
        }
        let x0 = a.max(FIRST_PIXEL);
        let x1 = b.min(FIRST_PIXEL + WIDTH as u16);
        if x0 >= x1 {
            return;
        }
        let (x0, x1) = (usize::from(x0 - FIRST_PIXEL), usize::from(x1 - FIRST_PIXEL));
        if picture {
            self.draw(x0, x1, mode, shown);
        }
    }

    /// The column reads whose dots are from `a` up to `b`: mode 4's 32 columns from dot 15 plus the
    /// fine scroll, 8 apart (each 8 dots before it shows); the TMS9918A's graphics modes the same
    /// without scroll, and its text modes' 40 characters from dot 23, 6 apart (guess, as for the
    /// module).
    fn fetch(&mut self, a: u16, b: u16, mode: Mode, active: u16) {
        let (base, step, count) = match mode {
            Mode::Mode4 => (15 + u16::from(self.scroll_x & 7), 8, 32),
            m if m.is_text() => (FIRST_PIXEL, 6, 40),
            _ => (15, 8, 32),
        };
        let first_at = |d: u16| if d <= base { 0 } else { (d - base).div_ceil(step) };
        let (lo, hi) = (first_at(a), first_at(b).min(count));
        if lo >= hi {
            return;
        }
        if mode == Mode::Mode4 {
            self.fetch_mode4_range(usize::from(lo), usize::from(hi), active);
        } else {
            for k in lo..hi {
                self.fetch_tms(usize::from(k), mode);
            }
        }
    }

    /// Reads mode 4's columns `lo..hi` (0 the first one drawn) of this line.
    ///
    /// - The scroll (MacDonald, section 9): X's top five bits count columns back from 32, so the
    ///   first column drawn is `32 - (X >> 3)`, and each after it the next, round from 31 to 0. Y
    ///   is added to the line; with 192 lines the name table has 28 rows, Y over 223 counts from
    ///   224, and the sum goes round at 224; with 224 or 240 it has 32 rows and goes round at 256.
    ///   Register 0's bit 7 makes Y 0 for columns 24 to 31, by the column counter.
    /// - The name table (section 7, register 2; SMS Power!'s "VDP Registers" page): with 192 lines
    ///   at register 2's bits 3 to 1 times $800, with 224 or 240 lines at its bits 3 and 2 times
    ///   $1000 plus $700; on the 315-5124 its bit 0 is ANDed with address bit 10 (the row's top
    ///   bit), which makes the lower rows repeat the upper ones ("Tilemap Mirroring" page).
    /// - The entry (section 9; "Tilemap" page): a little-endian word of the tile (bits 0 to 8),
    ///   horizontal flip (9), vertical flip (10), sprite palette (11) and priority (12).
    /// - The tile (section 8): 32 bytes, 4 for each row, bit planes 0 to 3, the first dot in bit 7.
    ///   On the 315-5124, register 3's bits 7 to 0 are ANDed with address bits 13 to 6 for planes
    ///   0 and 1, and register 4's bits 2 to 0 with bits 13 to 11 for planes 2 and 3 ("VDP
    ///   Registers" page; MacDonald only says that they "should be set").
    fn fetch_mode4_range(&mut self, lo: usize, hi: usize, active: u16) {
        let r = self.regs;
        let sms1 = self.model == Model::Sms1;
        let scroll_col = 32 - u16::from(self.scroll_x >> 3);
        let lock_right = r[0] & 0x80 != 0;
        let scroll_y = u16::from(self.scroll_y);

        let (y_scrolled, row_base_scrolled, y_locked, row_base_locked) = if active == 192 {
            let sy = if scroll_y >= 224 { scroll_y - 224 } else { scroll_y };
            // `self.line < 192` and `sy < 224`, so `self.line + sy < 416 < 448`.
            let sum = self.line + sy;
            let y_s = if sum >= 224 { sum - 224 } else { sum };
            let y_l = self.line;
            let nt_base = u16::from(r[2] & 0x0E) << 10;
            let nt_mask = if sms1 && r[2] & 1 == 0 { !0x400 } else { 0x3FFF };
            (
                y_s,
                (nt_base | ((y_s >> 3) << 6)) & nt_mask,
                y_l,
                (nt_base | ((y_l >> 3) << 6)) & nt_mask,
            )
        } else {
            let y_s = (self.line + scroll_y) & 0xFF;
            let y_l = self.line & 0xFF;
            let nt_base = (u16::from(r[2] & 0x0C) << 10) + 0x700;
            (y_s, nt_base + ((y_s >> 3) << 6), y_l, nt_base + ((y_l >> 3) << 6))
        };

        let sms1_mask01 = (u16::from(r[3]) << 6) | 0x3F;
        let sms1_mask23 = (u16::from(r[4] & 7) << 11) | 0x7FF;
        let vram = &*self.vram;

        for (offset, dst) in self.columns[lo..hi].iter_mut().enumerate() {
            let k = lo + offset;
            let column = (k as u16 + scroll_col) & 31;
            let (y, row_base) = if lock_right && k >= 24 {
                (y_locked, row_base_locked)
            } else {
                (y_scrolled, row_base_scrolled)
            };
            let name = usize::from(row_base + (column << 1));
            let word = u16::from(vram[name]) | (u16::from(vram[name | 1]) << 8);
            let row = if word & 0x400 != 0 { 7 - (y & 7) } else { y & 7 };
            let address = ((word & 0x1FF) << 5) | (row << 2);
            let mut planes = if sms1 {
                let a01 = usize::from(address & sms1_mask01);
                let a23 = usize::from(address & sms1_mask23);
                [vram[a01], vram[a01 | 1], vram[a23 | 2], vram[a23 | 3]]
            } else {
                let a = usize::from(address);
                [vram[a], vram[a + 1], vram[a + 2], vram[a + 3]]
            };
            if word & 0x200 != 0 {
                planes = planes.map(u8::reverse_bits);
            }
            let attr = ((word >> 11) & 1) as u8 | ((((word >> 12) & 1) as u8) << 1);
            *dst = Column { planes, attr };
        }
    }

    /// Reads TI's mode's column (or character) `k` of this line.
    ///
    /// The addresses are the TI data manual's table 3-2 and sections 2.4.1 to 2.4.4, as in sgemu's
    /// `forge-tms9918`. In Graphics II (and Young's modes that use its pattern tables) the 315-5124
    /// ANDs register 3's bits 6 to 0 and register 4's bits 1 and 0 with the address, as the
    /// TMS9918A does (MacDonald, section 15: "the exact same problem"); the 315-5246 and the Game
    /// Gear do not ("the unused bits of any register will not change the address the VDP forms, in
    /// mode 4 or any of the TMS9918 modes"). Register 1's bit 7, the TMS9918A's 4K/16K bit, does
    /// nothing (MacDonald, "What's New", 04/14/02: "it does nothing").
    fn fetch_tms(&mut self, k: usize, mode: Mode) {
        let r = self.regs;
        let y = self.line;
        let c = k as u16;
        let table = u16::from(r[2] & 0x0F) << 10;
        let name = if mode.is_text() {
            self.vram[usize::from(table | ((y >> 3) * 40 + c))]
        } else {
            self.vram[usize::from(table | ((y >> 3) << 5) | c)]
        };
        let name = u16::from(name);
        let third = ((y >> 6) << 8) | name;
        let masked = self.model == Model::Sms1;
        let patterns = u16::from(r[4] & 7) << 11;
        // Graphics II's way to a pattern, by the third of the screen.
        let thirds = |row: u16| {
            let base = u16::from(r[4] & 4) << 11;
            let mask = if masked { (u16::from(r[4] & 3) << 8) | 0xFF } else { 0x3FF };
            base | ((third & mask) << 3) | row
        };
        let (pattern, colour) = match mode {
            Mode::Graphics1 => {
                (patterns | (name << 3) | (y & 7), (u16::from(r[3]) << 6) | (name >> 3))
            }
            Mode::Graphics2 => {
                let base = u16::from(r[3] & 0x80) << 6;
                let mask = if masked { (u16::from(r[3] & 0x7F) << 6) | 0x3F } else { 0x1FFF };
                (thirds(y & 7), base | (((third << 3) | (y & 7)) & mask))
            }
            Mode::Multicolour => (patterns | (name << 3) | ((y >> 2) & 7), u16::MAX),
            Mode::Multicolour3 => (thirds((y >> 2) & 7), u16::MAX),
            Mode::Text | Mode::InvalidText => (patterns | (name << 3) | (y & 7), u16::MAX),
            Mode::Text3 => (thirds(y & 7), u16::MAX),
            Mode::Bars | Mode::Mode4 => (u16::MAX, u16::MAX),
        };
        let read = |a: u16| if a == u16::MAX { 0 } else { self.vram[usize::from(a & 0x3FFF)] };
        self.columns[k] = Column { planes: [read(pattern), read(colour), 0, 0], attr: 0 };
    }

    /// Draws dots `x0` up to `x1` of this line of the picture.
    fn draw(&mut self, x0: usize, x1: usize, mode: Mode, shown: bool) {
        let row = usize::from(self.line) * WIDTH;
        let backdrop = self.backdrop(mode);
        if !shown {
            // Blanked, the picture is the backdrop (MacDonald, section 7, register 1's BLK).
            self.drawing[row + x0..row + x1].fill(backdrop);
        } else if mode == Mode::Mode4 {
            self.draw_mode4(x0, x1, row, backdrop);
        } else {
            self.draw_tms(x0, x1, row, mode, backdrop);
        }
    }

    /// Mode 4's dots.
    ///
    /// - The tile's colour is its four bits from the background's or the sprites' palette, colour 0
    ///   too (MacDonald, section 9; SMS Power!'s "Tiles" page).
    /// - A sprite's dot (colour 1 to 15 of the sprites' palette) shows over the tile, unless the
    ///   tile has priority and its colour is not 0 (MacDonald, section 10: "for high priority
    ///   background tiles, only where there is a transparent pixel").
    /// - Left of the first column, which the fine scroll moves right, is the backdrop (section 9:
    ///   "this area is filled with the backdrop color"; sometimes "pattern data from sprite #0, but
    ///   exactly how this is selected is unknown", which is not done). Sprites show over it (guess).
    /// - Register 0's bit 5 covers dots 0 to 7 with the backdrop, sprites too (section 7: "Mask
    ///   column 0 with overscan color"), except on the Game Gear, where it does nothing ("Bits 0
    ///   and 5 have no effect on the GameGear in either mode").
    fn draw_mode4(&mut self, x0: usize, x1: usize, row: usize, backdrop: u16) {
        let fine = usize::from(self.scroll_x & 7);
        let mask = if self.regs[0] & 0x20 != 0 && self.model != Model::GameGear { 8 } else { 0 };
        let spr_pal = &self.cram[16..32];
        let line_has_sprites = self.sprites_dirty;
        // Left of the first column: the masked dots, and those that the fine scroll leaves.
        let left = mask.max(fine).min(x1);
        for x in x0..left {
            let sprite = if line_has_sprites { usize::from(self.sprites[x] & 0x0F) } else { 0 };
            self.drawing[row + x] =
                if x >= mask && sprite != 0 { spr_pal[sprite] } else { backdrop };
        }
        // Then a column at a time: the colour numbers of its 8 dots from the planes at once
        // (`forge_planar`), and the sprites looked at only where the column has any.
        let mut x = x0.max(left);
        while x < x1 {
            let start = (x - fine) & 7;
            let end = (start + (x1 - x)).min(8);
            let c = self.columns[(x - fine) >> 3];
            let dots = forge_planar::planes4(c.planes).to_le_bytes();
            let palette = &self.cram[usize::from(c.attr & 1) * 16..][..16];

            if start == 0 && end == 8 {
                let out = &mut self.drawing[row + x..row + x + 8];
                let col_sprites: [u8; 8] = if line_has_sprites {
                    self.sprites[x..x + 8].try_into().expect("8-dot column")
                } else {
                    [0; 8]
                };
                if u64::from_ne_bytes(col_sprites) == 0 {
                    for i in 0..8 {
                        out[i] = palette[usize::from(dots[i] & 0x0F)];
                    }
                } else {
                    let priority = c.attr & 2 != 0;
                    for i in 0..8 {
                        let index = dots[i] & 0x0F;
                        let sprite = col_sprites[i];
                        out[i] = if sprite != 0 && !(priority && index != 0) {
                            spr_pal[usize::from(sprite & 0x0F)]
                        } else {
                            palette[usize::from(index)]
                        };
                    }
                }
                x += 8;
            } else {
                let len = end - start;
                let out = &mut self.drawing[row + x..row + x + len];
                let sprites = &self.sprites[x..x + len];
                if !line_has_sprites || sprites.iter().all(|&s| s == 0) {
                    for (dot, &index) in out.iter_mut().zip(&dots[start..end]) {
                        *dot = palette[usize::from(index & 0x0F)];
                    }
                } else {
                    let priority = c.attr & 2 != 0;
                    for ((dot, &index), &sprite) in
                        out.iter_mut().zip(&dots[start..end]).zip(sprites)
                    {
                        let index = index & 0x0F;
                        *dot = if sprite != 0 && !(priority && index != 0) {
                            spr_pal[usize::from(sprite & 0x0F)]
                        } else {
                            palette[usize::from(index)]
                        };
                    }
                }
                x += len;
            }
        }
    }

    /// The dots of TI's modes, as on the TMS9918A (TI data manual, sections 2.4 to 2.4.5, as in
    /// sgemu's `forge-tms9918`): sprites over the pattern over the backdrop, colour 0 transparent.
    /// Text mode's 240 dots start 6 dots into the picture (table 3-3: a left border 6 dots wider
    /// than the graphics modes'), with register 7's two colours. Bars: four dots of the text colour
    /// and two of the backdrop in each character (Young, section 3.7).
    fn draw_tms(&mut self, x0: usize, x1: usize, row: usize, mode: Mode, backdrop: u16) {
        let text = self.regs[7];
        for x in x0..x1 {
            let index = match mode {
                Mode::Graphics1 | Mode::Graphics2 => {
                    let c = &self.columns[x >> 3];
                    if c.planes[0] & (0x80 >> (x & 7)) != 0 {
                        c.planes[1] >> 4
                    } else {
                        c.planes[1] & 15
                    }
                }
                Mode::Multicolour | Mode::Multicolour3 => {
                    let c = &self.columns[x >> 3];
                    if x & 7 < 4 { c.planes[0] >> 4 } else { c.planes[0] & 15 }
                }
                Mode::Text | Mode::Text3 | Mode::InvalidText if (6..246).contains(&x) => {
                    let c = &self.columns[(x - 6) / 6];
                    if c.planes[0] & (0x80 >> ((x - 6) % 6)) != 0 { text >> 4 } else { text & 15 }
                }
                Mode::Bars if (6..246).contains(&x) => {
                    if (x - 6) % 6 < 4 {
                        text >> 4
                    } else {
                        text & 15
                    }
                }
                _ => 0,
            };
            let sprite = if mode.is_text() { 0 } else { self.sprites[x] };
            let index = if sprite != 0 { sprite } else { index };
            self.drawing[row + x] =
                if index == 0 { backdrop } else { self.tms_colour(index, mode) };
        }
    }

    /// The colour of TI's colour `index` (0 to 15).
    ///
    /// The 315-5124 and 315-5246 show fixed colours ([`TMS_COLOURS`]). The Game Gear shows colour
    /// RAM's 16 to 31 (MacDonald, section 14: "all background and sprite graphics are shown using
    /// colors 16-31"). The invalid text mode "uses CRAM for colors instead of using a fixed palette"
    /// (section 6); that its colours are 16 to 31 too is a guess.
    fn tms_colour(&self, index: u8, mode: Mode) -> u16 {
        if self.model == Model::GameGear || mode == Mode::InvalidText {
            self.cram[16 + usize::from(index & 15)]
        } else {
            sms_colour(TMS_COLOURS[usize::from(index & 15)])
        }
    }

    /// The backdrop: register 7's colour, from the sprites' palette in mode 4 (MacDonald, section
    /// 7: "The backdrop color is taken from the sprite palette"), as TI's colour in TI's modes.
    pub(crate) fn backdrop(&self, mode: Mode) -> u16 {
        let index = self.regs[7] & 15;
        if mode == Mode::Mode4 {
            self.cram[16 + usize::from(index)]
        } else {
            self.tms_colour(index, mode)
        }
    }

    /// Looks up the sprites of the next line, and reads what they show on it.
    ///
    /// MacDonald, section 10: "On each scanline, the VDP parses the SAT to find which sprites will
    /// be displayed on the next line". It is done whether or not the display is on (FluBBa's VDP
    /// Test, "No disp, spr ovr": "sprite overflow still happens when the display is off"), on every
    /// line, against the V counter of the next line (guess: the documents say nothing of the
    /// border, and FluBBa's readme says sprites "offscreen in top/bottom border" still collide);
    /// but too many sprites flag only on the picture's lines ("Offscreen Y, no ovr"). The text
    /// modes have no sprites (TI data manual, section 2.4.4).
    fn look_up_sprites(&mut self) {
        let lines = self.lines() as u16;
        let next = (self.line + 1) % lines;
        let (mode, active) = self.mode();
        let v = timing::v_counter(self.video == Video::Pal, active, next);
        if self.sprites_dirty {
            self.sprites = [0; WIDTH];
            self.hits = [0; 4];
            self.sprites_dirty = false;
        }
        let counts = next < active;
        match mode {
            Mode::Mode4 => {
                if self.no_sprite_limit {
                    self.sprites_mode4::<64>(v, active, counts);
                } else {
                    self.sprites_mode4::<8>(v, active, counts);
                }
            }
            m if m.is_text() => {}
            _ => self.sprites_tms(v, counts),
        }
    }

    /// Mode 4's sprites for the line whose V counter is `v`.
    ///
    /// - The table (MacDonald, section 10; SMS Power!'s "Sprites" and "VDP Registers" pages): 256
    ///   bytes at register 5's bits 6 to 1 times $100; 64 vertical positions, then from byte $80 a
    ///   horizontal position and a tile for each. On the 315-5124, register 5's bit 0 is ANDed with
    ///   address bit 7 of those pairs.
    /// - A sprite is on the line when the line less its position less 1, in 8 bits, is below its
    ///   height (8, or 16 with register 1's bit 1, doubled by its bit 0): "a value of zero would
    ///   place a sprite on scanline 1". The look-up stops after 64, at a ninth sprite on the line,
    ///   which sets the overflow flag "regardless of the sprite X coordinate or pattern data", and
    ///   at a position of $D0 in 192-line mode only.
    /// - Tiles: register 6's bit 2 is the tile number's ninth bit; 8 x 16 sprites ignore the
    ///   number's bit 0 and take the next tile for their lower half. On the 315-5124 register 6's
    ///   bits 1 and 0 are ANDed with address bits 12 and 11 ("VDP Registers" page; MacDonald writes
    ///   "bits 8 and 6 of the tile index", which no address bit fits).
    /// - Zoom doubles the dots both ways. The 315-5124 widens only the first N - 4 of N sprites on a
    ///   line ("Sprites" page and register 1's notes: "if there are four or fewer sprites on a line,
    ///   those sprites will only be vertically zoomed"; MacDonald's section 10 says the first four
    ///   of eight instead, which is the same only for eight).
    /// - Each starts at its horizontal position, 8 dots to the left with register 0's bit 3, and
    ///   does not go round at either side. The first sprite in the table with a dot of a colour other
    ///   than 0 shows, and two such dots on one place are a collision.
    fn sprites_mode4<const LIMIT: usize>(&mut self, v: u8, active: u16, counts: bool) {
        let r = self.regs;
        let sms1 = self.model == Model::Sms1;
        let tall = r[1] & 2 != 0;
        let zoom = r[1] & 1 != 0;
        let height: u8 = (if tall { 16 } else { 8 }) << u8::from(zoom);
        let base = u16::from(r[5] & 0x7E) << 7;
        let mut found = [(0u8, 0u8); LIMIT];
        let mut count = 0;
        for i in 0..64u16 {
            let y = self.vram[usize::from(base | i)];
            if active == 192 && y == END_OF_SPRITES {
                break;
            }
            let row = v.wrapping_sub(y).wrapping_sub(1);
            if row < height {
                if count == LIMIT {
                    if counts {
                        self.overflow_pending = true;
                    }
                    break;
                }
                found[count] = (i as u8, row);
                count += 1;
            }
        }
        if count == 0 {
            return;
        }
        let pairs = if sms1 && r[5] & 1 == 0 { !0x80 } else { 0x3FFF };
        let tiles = u16::from(r[6] & 4) << 11;
        let tile_mask = if sms1 { (u16::from(r[6] & 3) << 11) | !0x1800 } else { 0x3FFF };
        let shift = if r[0] & 8 != 0 { 8 } else { 0 };
        let mut present = [0u64; 4];
        for (j, &(i, row)) in found[..count].iter().enumerate() {
            let row = if zoom { row >> 1 } else { row };
            let pair = (base | 0x80 | (u16::from(i) << 1)) & pairs;
            let x = self.vram[usize::from(pair)];
            let mut tile = u16::from(self.vram[usize::from(pair | 1)]);
            if tall {
                tile &= 0xFE;
            }
            let a = usize::from((tiles | (tile << 5) | (u16::from(row) << 2)) & tile_mask & 0x3FFF);
            let planes = [self.vram[a], self.vram[a | 1], self.vram[a | 2], self.vram[a | 3]];
            if planes == [0; 4] {
                continue;
            }
            let wide = zoom && (!sms1 || j + 4 < count);
            let start = i16::from(x) - shift;
            let width = if wide { 16i16 } else { 8 };
            if start + width <= 0 || start >= WIDTH as i16 {
                continue;
            }
            let dots = forge_planar::planes4(planes).to_le_bytes();
            let lo = (-start).max(0) as usize;
            let hi = (WIDTH as i16 - start).min(width) as usize;
            if !wide {
                for (dot, &colour) in dots[lo..hi].iter().enumerate() {
                    if colour != 0 {
                        self.put_sprite_dot(
                            &mut present,
                            (start + (lo + dot) as i16) as usize,
                            colour,
                        );
                    }
                }
            } else {
                for dot in lo..hi {
                    let colour = dots[dot >> 1];
                    if colour != 0 {
                        self.put_sprite_dot(&mut present, (start + dot as i16) as usize, colour);
                    }
                }
            }
        }
        if present != [0; 4] {
            self.sprites_dirty = true;
        }
    }

    /// TI's modes' sprites for the line whose V counter is `v`, as on the TMS9918A (TI data
    /// manual, section 2.4.5, as in sgemu's `forge-tms9918`): 32 in the table at register 5 times
    /// $80, four on a line, a fifth sets the fifth sprite flag and its number, the list ends at a
    /// position of 208; 8 x 8 or 16 x 16 (four tiles from a number with its low two bits clear),
    /// magnified to twice; the early clock bit moves a sprite 32 dots left, and register 0's bit 3
    /// another 8 ("Bit 3 of register $00 (early clock) also affects sprites in the TMS9918 modes",
    /// MacDonald, section 15). Any two dots of sprites on one place collide, whatever their colours
    /// (section 2.3.2). While no fifth sprite flags, the number is the sprite where the look-up
    /// stopped (Young, section 4.3).
    fn sprites_tms(&mut self, v: u8, counts: bool) {
        let r = self.regs;
        let base = u16::from(r[5] & 0x7F) << 7;
        let size = r[1] & 2 != 0;
        let mag = r[1] & 1 != 0;
        let height: u8 = (if size { 16 } else { 8 }) << u8::from(mag);
        let mut found = [(0u8, 0u8); 32];
        let limit = if self.no_sprite_limit { 32 } else { 4 };
        let mut count = 0;
        let mut stop = 31;
        let mut fifth = None;
        for i in 0..32u8 {
            let y = self.vram[usize::from(base | (u16::from(i) << 2))];
            if y == END_OF_SPRITES {
                stop = i;
                break;
            }
            let row = v.wrapping_sub(y).wrapping_sub(1);
            if row < height {
                if count == limit {
                    fifth = Some(i);
                    stop = i;
                    break;
                }
                found[count] = (i, row);
                count += 1;
            }
        }
        match fifth {
            Some(number) if counts => {
                self.overflow_pending = true;
                self.pending_number = number;
            }
            _ => {
                if !self.overflow {
                    self.fifth_number = stop;
                }
            }
        }
        let patterns = u16::from(r[6] & 7) << 11;
        let shift = if r[0] & 8 != 0 { 8 } else { 0 };
        let mut present = [0u64; 4];
        for &(i, row) in &found[..count] {
            let row = u16::from(if mag { row >> 1 } else { row });
            let entry = base | (u16::from(i) << 2);
            let x = self.vram[usize::from(entry | 1)];
            let name = u16::from(self.vram[usize::from(entry | 2)]);
            let tag = self.vram[usize::from(entry | 3)];
            let bits = if size {
                let at = patterns | ((name & 0xFC) << 3) | (row & 15);
                (u16::from(self.vram[usize::from(at)]) << 8)
                    | u16::from(self.vram[usize::from(at | 16)])
            } else {
                u16::from(self.vram[usize::from(patterns | (name << 3) | (row & 7))]) << 8
            };
            let m = u8::from(mag);
            let width = (if size { 16i16 } else { 8 }) << m;
            let start = i16::from(x) - if tag & 0x80 != 0 { 32 } else { 0 } - shift;
            for dot in 0..width {
                let sx = start + dot;
                if !(0..WIDTH as i16).contains(&sx) || bits & (0x8000 >> (dot >> m)) == 0 {
                    continue;
                }
                self.put_sprite_dot(&mut present, sx as usize, tag & 15);
            }
        }
        if present != [0; 4] {
            self.sprites_dirty = true;
        }
    }

    /// A sprite's dot at `x` of colour `colour` (0 in TI's modes for a transparent one that still
    /// collides): the first one there shows, and a second makes a collision.
    fn put_sprite_dot(&mut self, present: &mut [u64; 4], x: usize, colour: u8) {
        let bit = 1u64 << (x & 63);
        if present[x >> 6] & bit != 0 {
            self.hits[x >> 6] |= bit;
        } else {
            present[x >> 6] |= bit;
        }
        if self.sprites[x] == 0 {
            self.sprites[x] = colour;
        }
    }

    /// The picture is finished: makes what [`Vdp::picture`] gives.
    fn finish(&mut self, active: u16) {
        let (mode, _) = self.mode();
        self.shown_active = active;
        self.shown_backdrop = self.backdrop(mode);
        self.shown_kind = match (self.model, self.sms_mode) {
            (Model::GameGear, false) => SHOWN_WINDOW,
            (Model::GameGear, true) => SHOWN_SHRUNK,
            _ => SHOWN_FULL,
        };
        self.make_shown();
    }

    /// Makes the shown picture from the drawn one, as `shown_kind` says.
    pub(crate) fn make_shown(&mut self) {
        let active = usize::from(self.shown_active);
        match self.shown_kind {
            SHOWN_WINDOW => lcd::window(&self.drawing[..], &mut self.finished[..]),
            SHOWN_SHRUNK => {
                lcd::shrink(&self.drawing[..], active, self.shown_backdrop, &mut self.finished[..]);
            }
            _ => {
                let n = active * WIDTH;
                self.finished[..n].copy_from_slice(&self.drawing[..n]);
            }
        }
    }
}

/// Whether any of dots `x0` up to `x1` is set in `hits`.
fn any_hit(hits: &[u64; 4], x0: usize, x1: usize) -> bool {
    let mut x = x0;
    while x < x1 {
        let word = x >> 6;
        let end = ((word + 1) << 6).min(x1);
        let n = end - x;
        let mask = if n == 64 { u64::MAX } else { ((1u64 << n) - 1) << (x & 63) };
        if hits[word] & mask != 0 {
            return true;
        }
        x = end;
    }
    false
}
