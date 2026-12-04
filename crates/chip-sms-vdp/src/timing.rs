//! When in a line things happen, the counters, and the display mode that the registers select.
//!
//! # A line
//!
//! A line has 342 dots of two input clocks each. Here a line begins where the V counter changes,
//! and its dots are counted from there, 0 to 341.
//!
//! FluBBa's SMS VDP Test readme (v1.31) gives the H counter as "the HClock (-47 -> 294) divided by
//! 2 or the MClock (0 -> 683)-94 divided by 4": MClock counts the line's 684 input clocks, and
//! HClock its 342 dots, 0 being the first dot of the picture. The same readme gives the moments of
//! events as H counter values, measured on a Master System: the frame interrupt at $F3, the line
//! interrupt at $F3, the V counter's change at $F4, and the frame and overflow flags at $F5. Its
//! "HClock" numbers for those events (-18, -17, -16 and -15) only agree with those H counter values
//! as Z80 cycles: MClock = 96 + 3 x cycle gives $F3, $F3, $F4 and $F5 through the readme's formula
//! (our reading: the readme does not say what unit they are in). So the V counter changes at MClock
//! 48, and that is dot 0 here:
//!
//! | What | Readme | MClock | Our clock in the line | Our dot |
//! |---|---|---|---|---|
//! | V counter changes | -16, $F4 | 48 | 0 | 0 |
//! | frame and overflow flags | -15, $F5 | 51 | 3 | 1 (seen from clock 3) |
//! | first dot of the picture | HClock 0 | 94 | 46 | 23 |
//! | frame `/INT`, X scroll latched | -18, $F3 | 42 | 678 of the line before | 339 (seen from 679) |
//! | line `/INT` | -17, $F3 | 45 | 681 of the line before | 340 (seen from 681) |
//!
//! Something done at a dot is seen by an access after the dot's first clock. The readme says the X
//! scroll is latched "between HClock -18 & -17": a write at the Z80 cycle of -18 (our clock 678) is
//! still taken, and one at -17 (681) is not, which is what the latch at dot 339 does.

/// Dots in a line.
pub const DOTS: u16 = 342;

/// The dot that shows the picture's first pixel (HClock 0: see the module's table).
pub const FIRST_PIXEL: u16 = 23;

/// The dot after which the frame flag and the overflow flag can be read: H counter $F5 (FluBBa's
/// readme, "VINT flag is set at ... (HCount 0xF5)", "OVR flag is set at ... (HCount 0xF5)").
pub const FLAG_DOT: u16 = 1;

/// How many dots after two sprites' dots are drawn on one place the collision flag can be read.
///
/// FluBBa's readme describes his test "Spr col correct HC" as checking "that colliding pixels at
/// xpos 0x83 gives a HCount of (second) 0x47": a status read in the second dot of H counter $47
/// (dot 166) sees the flag, one in the first (dot 165) does not. msemu draws x = $83 at dot 154
/// ([`FIRST_PIXEL`] + $83, which MacDonald's section 11 and the readme's H counter put there), so
/// the flag comes 12 dots later; 11 would pass the test too (guess between them). The readme's
/// summary, "COL flag is set at the pixel it occurs", would instead put the picture 12 dots later
/// against the H counter than MacDonald's table, measured on a Genesis, has it; nothing else that
/// was run tells the two apart.
pub const COLLISION_DELAY: u16 = 12;

/// The dot where the sprites of the next line are looked up: right after the last dot whose
/// collision can still be flagged ([`COLLISION_DELAY`] after the picture's last pixel), as the
/// look-up replaces what the line's sprites show (guess: MacDonald's "Sega Master System VDP
/// documentation", section 10, says that the table is parsed "on each scanline" for the next, and
/// no document says when in the line).
pub const SPRITE_DOT: u16 = FIRST_PIXEL + 256 + COLLISION_DELAY;

/// The dot of H counter $F3 at the end of a line: the frame interrupt goes out, the X scroll of the
/// next line is latched (FluBBa's readme: "VINT occur at ... (HCount 0xF3)", "XScroll is latched
/// between HClock -18 & -17 (HCount 0xF3)"), and at the end of the frame's last line the Y scroll
/// (guess for the place in the line: MacDonald, section 9, and SMS Power!'s "Tilemap" page only say
/// that it is taken once, before the picture is drawn).
pub const LATCH_DOT: u16 = 339;

/// The dot where the line counter counts and the line interrupt goes out: FluBBa's readme, "HINT
/// occur at HClock -17 (HCount 0xF3)", one Z80 cycle after the frame interrupt.
pub const LINE_DOT: u16 = 340;

/// Whether the line counter counts down at the end of `line` (at [`LINE_DOT`]), rather than being
/// loaded from register 10.
///
/// MacDonald (section 12) says that it counts "on lines 0-191 and 192" (of a 192-line picture) and
/// is loaded "on lines 193-261", and that the frame interrupt comes "on line $C1". The frame
/// interrupt comes at H counter $F3 (FluBBa's readme), just before the V counter changes to $C1, so
/// an event at $F3 is "on" the line whose V counter comes next. Read the same way, the counter
/// counts at the end of the line before each of lines 0 to 192, and is loaded at the end of the
/// line before each of lines 193 to 261. So with register 10 = N, the first line interrupt comes at
/// the end of line N - 1, and its handler reads the V counter as N: what FluBBa's test "Line IRQ
/// VCount" wants on a Master System (it passes with this, and fails with the count one line later).
#[must_use]
pub fn line_counter_counts(line: u16, lines: u16, active: u16) -> bool {
    (line + 1) % lines <= active
}

/// The H counter at a dot: HClock is the dot less 23 up to 295, and runs on from -46 after that;
/// the counter is HClock divided by 2, in 8 bits (FluBBa's readme). The counter has 9 bits, of
/// which the top 8 are read (MacDonald, section 11), so every value lasts two dots: $00 to $93,
/// then $E9 to $FF, as the TMS9918A's counter runs 0 to 295 and then 466 to 511 (Sergio Maggi's
/// 1978 timing diagram, in sgemu's `docs/hw/vdp.md`). The readme's range "-47 -> 294" is one dot
/// off at both ends from that: read with it, $93 and $E8 would last one dot each, and FluBBa's
/// test "HCounter correct" fails.
#[must_use]
pub fn h_counter(dot: u16) -> u8 {
    let dot = i32::from(dot);
    let hclock = if dot <= 318 { dot - 23 } else { dot - 365 };
    (hclock >> 1) as u8
}

/// The display mode that registers 0 and 1 select.
///
/// The bits: M4 is register 0's bit 2, register 0's bit 1 is TI's M3, register 1's bit 4 TI's M1
/// and its bit 3 TI's M2. MacDonald, section 6 ("Display modes"), lists all sixteen for each chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Mode 4, the Sega mode.
    Mode4,
    /// TI's Graphics I.
    Graphics1,
    /// TI's Graphics II.
    Graphics2,
    /// TI's multicolour mode.
    Multicolour,
    /// Multicolour with Graphics II's three pattern tables (Sean Young's "mode 2+3").
    Multicolour3,
    /// TI's text mode.
    Text,
    /// Text with Graphics II's three pattern tables (Young's "mode 1+2").
    Text3,
    /// TI's M1 and M2 together: bars of the text colours (Young, section 3.7).
    Bars,
    /// M4 with M1 where no taller picture is selected: MacDonald's "invalid text mode".
    InvalidText,
}

impl Mode {
    /// The modes of 40 characters 6 dots wide, which have no sprites.
    #[must_use]
    pub fn is_text(self) -> bool {
        matches!(self, Mode::Text | Mode::Text3 | Mode::Bars | Mode::InvalidText)
    }
}

/// The mode and the lines of the picture (192, 224 or 240), from registers 0 and 1.
///
/// MacDonald, section 6: with M4 set, the 315-5124 shows mode 4 when M1 is clear and the invalid
/// text mode when it is set. On the 315-5246 and the Game Gear, M1 and M3 select the height only
/// when register 0's bit 1 is set: M1 alone 224 lines, M3 alone 240, both 192; with that bit clear,
/// M1 gives the invalid text mode. SMS Power!'s "VDP Registers" page agrees that the taller
/// pictures are the 315-5246's only. Without M4, TI's modes are chosen as on the TMS9918A.
#[must_use]
pub fn mode(sms1: bool, r0: u8, r1: u8) -> (Mode, u16) {
    let m1 = r1 & 0x10 != 0;
    let m2 = r1 & 0x08 != 0;
    let m3 = r0 & 0x02 != 0;
    if r0 & 0x04 != 0 {
        return match (sms1, m1, m3, m2) {
            (true, true, ..) => (Mode::InvalidText, 192),
            (true, false, ..) => (Mode::Mode4, 192),
            (false, true, false, _) => (Mode::InvalidText, 192),
            (false, true, true, false) => (Mode::Mode4, 224),
            (false, false, true, true) => (Mode::Mode4, 240),
            (false, ..) => (Mode::Mode4, 192),
        };
    }
    let mode = match (m1, m2, m3) {
        (false, false, false) => Mode::Graphics1,
        (false, false, true) => Mode::Graphics2,
        (false, true, false) => Mode::Multicolour,
        (false, true, true) => Mode::Multicolour3,
        (true, false, false) => Mode::Text,
        (true, false, true) => Mode::Text3,
        (true, true, _) => Mode::Bars,
    };
    (mode, 192)
}

/// The V counter on line `line` of the frame (0 is the picture's first), for a picture of
/// `active` lines.
///
/// MacDonald, section 11, and SMS Power!'s "Scanline Counter" page give the same runs: NTSC
/// $00-$DA then $D5-$FF (192 lines), $00-$EA then $E5-$FF (224), $00-$FF then $00-$06 (240); PAL
/// $00-$F2 then $BA-$FF (192), $00-$FF, $00-$02 then $CA-$FF (224), $00-$FF, $00-$0A then $D2-$FF
/// (240). The NTSC 240-line run has 263 values; this frame has 262 lines (MacDonald: "262 scanlines
/// per frame"), so it ends at $05. The documents give the counter for a frame of one height; when
/// the height changes in the middle of a frame, it follows the new height from that line on (guess).
#[must_use]
pub fn v_counter(pal: bool, active: u16, line: u16) -> u8 {
    let jump = match (pal, active) {
        (false, 192) => 0xDA,
        (false, 224) => 0xEA,
        (false, _) => u16::MAX,
        (true, 192) => 0xF2,
        (true, 224) => 0x102,
        (true, _) => 0x10A,
    };
    let back = if pal { 57 } else { 6 };
    if line <= jump { line as u8 } else { (line - back) as u8 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_h_counter_runs_from_f4_through_93_and_from_e9_in_a_line_two_dots_a_value() {
        assert_eq!(h_counter(0), 0xF4);
        assert_eq!(h_counter(FIRST_PIXEL), 0x00);
        assert_eq!(h_counter(FIRST_PIXEL + 255), 0x7F);
        assert_eq!((h_counter(317), h_counter(318)), (0x93, 0x93));
        assert_eq!((h_counter(319), h_counter(320)), (0xE9, 0xE9));
        assert_eq!(h_counter(341), 0xF4);
        for value in (0x00..=0x93).chain(0xE9..=0xFF) {
            let dots = (0..DOTS).filter(|&dot| h_counter(dot) == value).count();
            assert_eq!(dots, 2, "{value:02X}");
        }
        assert_eq!(h_counter(LATCH_DOT), 0xF3);
        assert_eq!(h_counter(FLAG_DOT), 0xF5);
    }

    #[test]
    fn every_v_counter_run_has_the_frames_number_of_lines() {
        for (pal, lines) in [(false, 262), (true, 313)] {
            for active in [192, 224, 240] {
                let values: Vec<u8> = (0..lines).map(|l| v_counter(pal, active, l)).collect();
                assert_eq!(values[0], 0);
                assert_eq!(
                    values[usize::from(lines) - 1],
                    if pal || active != 240 { 0xFF } else { 5 }
                );
            }
        }
    }
}
