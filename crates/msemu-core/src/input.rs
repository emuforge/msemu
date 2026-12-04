//! The controllers: two pads, the pause or Start button, and the reset button.
//!
//! **The bits** are SMS Power!'s "Peripheral Ports": port $DC has pad A's up, down, left, right, TL
//! (button 1) and TR (button 2), then pad B's up and down; port $DD has pad B's left, right, TL and
//! TR, the reset button, the cartridge's CONT line, and the two TH lines. All are low while pressed
//! ("Joypad").

/// The buttons of one pad, as bits of the `u16` that [`crate::Console::run_frame`] takes.
pub mod button {
    /// Up.
    pub const UP: u16 = 1 << 0;
    /// Down.
    pub const DOWN: u16 = 1 << 1;
    /// Left.
    pub const LEFT: u16 = 1 << 2;
    /// Right.
    pub const RIGHT: u16 = 1 << 3;
    /// Button 1 (TL).
    pub const ONE: u16 = 1 << 4;
    /// Button 2 (TR).
    pub const TWO: u16 = 1 << 5;
    /// The Master System's pause button, or the Game Gear's Start. Only player 1's counts.
    pub const START: u16 = 1 << 6;
    /// The Master System's reset button, where it has one. Only player 1's counts.
    pub const RESET: u16 = 1 << 7;
    /// All of them.
    pub const ALL: u16 = (1 << 8) - 1;
}

/// The pads, and the TH and TR lines that port $3F drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pads {
    held: [u16; 2],
    /// What was last written to port $3F. At power on all four lines are inputs (bits 0 to 3 set)
    /// ("Peripheral Ports").
    pub(crate) control: u8,
}

impl Default for Pads {
    fn default() -> Self {
        Self { held: [0; 2], control: 0x0F }
    }
}

impl Pads {
    /// The buttons now held.
    pub fn set(&mut self, held: [u16; 2]) {
        self.held = held;
    }

    /// Player 1's pause or Start.
    #[must_use]
    pub fn start(&self) -> bool {
        self.held[0] & button::START != 0
    }

    /// Player 1's reset.
    #[must_use]
    pub fn reset(&self) -> bool {
        self.held[0] & button::RESET != 0
    }

    /// A line that port $3F makes an output reads what it drives, and an input reads the pad, which
    /// pulls TH high (no pad here drives it). On a Japanese machine, a TH line that is an output
    /// reads 0 ("Peripheral Ports", "Region Detection").
    fn line(&self, direction: u8, level: u8, pressed: bool, japanese_th: bool) -> bool {
        if self.control & direction != 0 {
            !pressed
        } else if japanese_th {
            false
        } else {
            self.control & level != 0
        }
    }

    /// Port $DC.
    #[must_use]
    pub fn dc(&self) -> u8 {
        let [a, b] = self.held;
        let tr = self.line(0x01, 0x10, a & button::TWO != 0, false);
        let low = !(a & 0x1F) as u8 & 0x1F | u8::from(tr) << 5;
        low | (!(b & 0x03) as u8 & 0x03) << 6
    }

    /// Port $DD. `reset_button`: whether the console has one; `japanese`: how TH reads back.
    #[must_use]
    pub fn dd(&self, reset_button: bool, japanese: bool) -> u8 {
        let b = self.held[1];
        let tr = self.line(0x04, 0x40, b & button::TWO != 0, false);
        let reset = !(reset_button && self.reset());
        let a_th = self.line(0x02, 0x20, false, japanese);
        let b_th = self.line(0x08, 0x80, false, japanese);
        (!(b >> 2 & 0x07) as u8 & 0x07)
            | u8::from(tr) << 3
            | u8::from(reset) << 4
            // CONT reads 1 on the 8-bit consoles.
            | 1 << 5
            | u8::from(a_th) << 6
            | u8::from(b_th) << 7
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_held_reads_all_ones() {
        let pads = Pads::default();
        assert_eq!((pads.dc(), pads.dd(true, false)), (0xFF, 0xFF));
    }

    #[test]
    fn each_button_is_its_own_bit_low() {
        let mut pads = Pads::default();
        pads.set([button::UP | button::TWO | button::RESET, button::DOWN | button::TWO]);
        assert_eq!(pads.dc(), !(0x01 | 0x20 | 0x80));
        assert_eq!(pads.dd(true, false), !(0x08 | 0x10));
        assert_eq!(pads.dd(false, false), !0x08);
    }

    #[test]
    fn th_as_an_output_reads_back_outside_japan_and_low_in_japan() {
        // TH of both ports out and high; TR in.
        let mut pads = Pads { control: 0xA5, ..Pads::default() };
        assert_eq!(pads.dd(true, false) & 0xC0, 0xC0);
        assert_eq!(pads.dd(true, true) & 0xC0, 0x00);
        pads.control = 0x05; // TH out, low
        assert_eq!(pads.dd(true, false) & 0xC0, 0x00);
    }
}
