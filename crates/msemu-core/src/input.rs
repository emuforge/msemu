//! The controller ports: what is plugged into each, the lines that it drives, and how ports $DC,
//! $DD and $3F read and write them.
//!
//! **The bits** are SMS Power!'s "Peripheral Ports": port $DC has port A's up, down, left, right,
//! TL and TR, then port B's up and down; port $DD has port B's left, right, TL and TR, the reset
//! button, the cartridge's CONT line, and the two TH lines. A line reads 1 when nothing pulls it
//! low: an input that nothing is plugged into, or a button that is not pressed ("Peripheral Ports",
//! "Joypad").
//!
//! **The devices** ([`Device`]) are the control pad, the Light Phaser (`crate::phaser`) and the
//! Paddle (`crate::paddle`). Each drives the port's lines in its own way; `docs/hw/controllers.md`
//! says how, and what it rests on. The Sports Pad is not here: no document that we read describes
//! it.

/// The buttons of one pad, as bits of the `u16` that [`crate::Machine::run_frame`] takes.
pub mod button {
    /// Up.
    pub const UP: u16 = 1 << 0;
    /// Down.
    pub const DOWN: u16 = 1 << 1;
    /// Left.
    pub const LEFT: u16 = 1 << 2;
    /// Right.
    pub const RIGHT: u16 = 1 << 3;
    /// Button 1 (TL): the Light Phaser's trigger and the Paddle's button too.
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

/// What is plugged into a controller port.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    /// The control pad: four directions and two buttons.
    #[default]
    Pad,
    /// The Light Phaser: the trigger on TL and the light sensor on TH (`crate::phaser`).
    Phaser,
    /// The Paddle Control HPD-200, which was sold in Japan: it sends its knob's position four
    /// bits at a time, and changes between them by its own clock (`crate::paddle`).
    Paddle,
    /// The paddle that games outside Japan look for, which was never sold: the console chooses
    /// the four bits with TH (`crate::paddle`).
    ExportPaddle,
}

impl Device {
    /// Every device, in the order that the app's setting lists them.
    pub const ALL: [Self; 4] = [Self::Pad, Self::Phaser, Self::Paddle, Self::ExportPaddle];

    /// Whether it is aimed, or turned, with something that points: the Light Phaser and the paddles.
    #[must_use]
    pub fn points(self) -> bool {
        self != Self::Pad
    }
}

/// The lines of one port as bits, 1 where the line is high: up, down, left, right, TL, TR and TH
/// in bits 0 to 6.
pub type Lines = u8;

/// The TL line.
pub const TL: Lines = 1 << 4;
/// The TR line.
pub const TR: Lines = 1 << 5;
/// The TH line.
pub const TH: Lines = 1 << 6;

/// A port where nothing pulls a line low.
pub const IDLE: Lines = 0x7F;

/// The lines that a pad drives with these buttons held: each button pulls its line low, and the
/// pad leaves TH alone, which the console pulls high ("Joypad", "Peripheral Ports").
#[must_use]
pub fn pad_lines(held: u16) -> Lines {
    !(held as u8) & 0x3F | TH
}

/// What is plugged in, what is held, and the TH and TR lines that port $3F drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ports {
    pub(crate) devices: [Device; 2],
    pub(crate) held: [u16; 2],
    /// Where each Light Phaser points: a dot of the picture, or none.
    pub(crate) aim: [Option<(u16, u16)>; 2],
    /// Where each paddle's knob is: 0 all the way anticlockwise, 255 all the way clockwise.
    pub(crate) knob: [u8; 2],
    /// What was last written to port $3F. At power on all four lines are inputs (bits 0 to 3 set)
    /// ("Peripheral Ports").
    pub(crate) control: u8,
}

impl Default for Ports {
    fn default() -> Self {
        Self {
            devices: [Device::Pad; 2],
            held: [0; 2],
            aim: [None; 2],
            knob: [128; 2],
            control: 0x0F,
        }
    }
}

impl Ports {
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

    /// Whether port $3F makes a port's TH line an output (0 for port A, 1 for port B).
    #[must_use]
    pub fn th_is_output(&self, port: usize) -> bool {
        self.control & (0x02 << (2 * port)) == 0
    }

    /// The level that port $3F gives a port's TH line while it is an output.
    #[must_use]
    pub fn th_level(&self, port: usize) -> bool {
        self.control & (0x20 << (2 * port)) != 0
    }

    /// What the console reads of a TR or TH line. One that port $3F makes an output reads what it
    /// drives, and one that is an input reads the port. On a Japanese machine a TH line that is an
    /// output reads 0 ("Peripheral Ports", "Region Detection").
    fn line(&self, direction: u8, level: u8, input: bool, japanese_th: bool) -> bool {
        if self.control & direction != 0 {
            input
        } else if japanese_th {
            false
        } else {
            self.control & level != 0
        }
    }

    /// Port $DC, with the lines that ports A and B drive now.
    #[must_use]
    pub fn dc(&self, [a, b]: [Lines; 2]) -> u8 {
        let tr = self.line(0x01, 0x10, a & TR != 0, false);
        (a & 0x1F) | u8::from(tr) << 5 | (b & 0x03) << 6
    }

    /// Port $DD, with the lines that ports A and B drive now. `reset_button`: whether the console
    /// has one; `japanese`: how TH reads back.
    #[must_use]
    pub fn dd(&self, [a, b]: [Lines; 2], reset_button: bool, japanese: bool) -> u8 {
        let tr = self.line(0x04, 0x40, b & TR != 0, false);
        let reset = !(reset_button && self.reset());
        let a_th = self.line(0x02, 0x20, a & TH != 0, japanese);
        let b_th = self.line(0x08, 0x80, b & TH != 0, japanese);
        (b >> 2 & 0x07)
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

    fn pads(ports: &Ports) -> [Lines; 2] {
        ports.held.map(pad_lines)
    }

    #[test]
    fn nothing_held_reads_all_ones() {
        let ports = Ports::default();
        assert_eq!((ports.dc(pads(&ports)), ports.dd(pads(&ports), true, false)), (0xFF, 0xFF));
    }

    #[test]
    fn each_button_is_its_own_bit_low() {
        let mut ports = Ports::default();
        ports.set([button::UP | button::TWO | button::RESET, button::DOWN | button::TWO]);
        assert_eq!(ports.dc(pads(&ports)), !(0x01 | 0x20 | 0x80));
        assert_eq!(ports.dd(pads(&ports), true, false), !(0x08 | 0x10));
        assert_eq!(ports.dd(pads(&ports), false, false), !0x08);
    }

    #[test]
    fn th_as_an_output_reads_back_outside_japan_and_low_in_japan() {
        // TH of both ports out and high; TR in.
        let mut ports = Ports { control: 0xA5, ..Ports::default() };
        assert_eq!(ports.dd(pads(&ports), true, false) & 0xC0, 0xC0);
        assert_eq!(ports.dd(pads(&ports), true, true) & 0xC0, 0x00);
        ports.control = 0x05; // TH out, low
        assert_eq!(ports.dd(pads(&ports), true, false) & 0xC0, 0x00);
    }

    #[test]
    fn a_th_line_that_is_an_input_reads_what_the_device_drives() {
        let ports = Ports::default();
        let lines = [IDLE & !TH, IDLE];
        assert_eq!(ports.dd(lines, true, false) & 0xC0, 0x80);
        assert_eq!(ports.dd([IDLE, IDLE & !TH], true, true) & 0xC0, 0x40);
    }

    #[test]
    fn the_direction_lines_read_as_the_device_drives_them() {
        let ports = Ports::default();
        // Port A drives 1010 on its directions, port B 0101.
        let lines = [IDLE & !0x05, IDLE & !0x0A];
        assert_eq!(ports.dc(lines) & 0xCF, 0x4A);
        assert_eq!(ports.dd(lines, true, false) & 0x03, 0x01);
    }
}
