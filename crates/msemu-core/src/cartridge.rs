//! The cartridge: its ROM, its RAM, its mapper, and the header that says which console it is for.
//!
//! **A cartridge does not say which mapper it has.** In this order, the board is:
//! 1. what our own table says, by the SHA-1 of its data ([`BOARDS`]), made from what games do in our
//!    lab and never from another emulator's lists;
//! 2. Codemasters', when it has their header (below);
//! 3. otherwise Sega's, until the game's first write to its ROM decides another
//!    ([`Cartridge::write`]): a write to $0000-$0003 is an MSX-style board, to $4000 or $8000 a
//!    Codemasters one, and to $A000 a Korean one. Sega's mapper is written at $FFFC-$FFFF, which is
//!    RAM, so such a game never writes to its ROM. This order is our heuristic.
//!
//! The mappers are as SMS Power!'s "Mappers" page describes them.

use std::fmt;

use forge_state::{StateIo, Stateful, state_enum};

/// The mappers there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mapper {
    /// Sega's (315-5208, 315-5235, 315-5365): $FFFD-$FFFF choose the 16 KB banks of slots 0 to 2,
    /// and $FFFC the RAM. The first 1 KB is always bank 0's.
    Sega,
    /// Codemasters': a write to $0000, $4000 or $8000 (or anywhere in that slot) chooses the bank.
    Codemasters,
    /// Korean: slots 0 and 1 are banks 0 and 1, and a write to $A000 chooses slot 2's bank.
    Korean,
    /// MSX-style: $0000-$3FFF is fixed, and writes to $0000-$0003 choose 8 KB banks for $8000,
    /// $A000, $4000 and $6000.
    Msx,
    /// As [`Mapper::Msx`], with the last 8 KB bank at $0000 and the second at $2000.
    Nemesis,
    /// Janggun's: 8 KB banks at $4000, $6000, $8000 and $A000, chosen by writes there (bit 6 reverses
    /// the bits of what is read), and 16 KB ones by $FFFE and $FFFF.
    Janggun,
}

/// What the table says of each board that is known, by the SHA-1 of the cartridge's data in lower
/// case. Made from what games do in our lab, with what was seen beside each.
pub const BOARDS: &[(&str, Mapper)] = &[];

/// Which console a cartridge's header is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    /// A Japanese Master System or Mark III (region code 3).
    SmsJapan,
    /// A Master System outside Japan (4).
    SmsExport,
    /// A Japanese Game Gear (5).
    GgJapan,
    /// A Game Gear outside Japan (6), or anywhere (7).
    GgExport,
}

/// Why a file cannot be a cartridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// It is empty.
    Empty,
    /// It is bigger than any mapper can show (4 MB).
    TooBig(usize),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "the file is empty"),
            Self::TooBig(size) => write!(f, "{size} bytes is more than any cartridge has"),
        }
    }
}

impl std::error::Error for Error {}

/// Where an 8 KB window of $0000-$BFFF reads from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// The ROM, from this byte.
    Rom(usize),
    /// The cartridge's RAM, from this byte.
    Ram(usize),
}

/// The cartridge's RAM: the most that Sega's mapper has, two banks of 16 KB (SMS Power!'s "Mappers").
pub const RAM_SIZE: usize = 0x8000;

/// A cartridge in the slot.
#[derive(Clone, Debug)]
pub struct Cartridge {
    rom: Vec<u8>,
    /// The ROM's size rounded up to a power of two, less one.
    mask: usize,
    mapper: Mapper,
    /// Whether the mapper is still Sega's guess, which the first write to the ROM can change.
    guessed: bool,
    /// Sega's $FFFC to $FFFF, Codemasters' or the 8 KB mappers' banks, as written.
    pub(crate) registers: [u8; 6],
    windows: [Source; 6],
    /// Whether bit 6 of a Janggun bank was set: reads from that window have their bits reversed.
    reversed: [bool; 6],
    /// Whether any window currently reverses read bits (fast gate for non-Janggun cartridges).
    has_reversed: bool,
    pub(crate) ram: Vec<u8>,
    /// Whether the game has ever turned its RAM on: only then is it kept as a save.
    pub(crate) ram_used: bool,
    made: Option<Made>,
    sha1: String,
}

impl Cartridge {
    /// A cartridge from a file of its ROM.
    ///
    /// # Errors
    /// The file is empty or too big.
    pub fn load(file: &[u8]) -> Result<Self, Error> {
        Self::load_with_mapper(file, None)
    }

    /// A cartridge from a file of its ROM, with an optional forced [`Mapper`] override.
    ///
    /// # Errors
    /// The file is empty or too big.
    pub fn load_with_mapper(file: &[u8], forced: Option<Mapper>) -> Result<Self, Error> {
        if file.is_empty() {
            return Err(Error::Empty);
        }
        if file.len() > 0x40_0000 {
            return Err(Error::TooBig(file.len()));
        }
        let sha1 = sha1_smol::Sha1::from(file).digest().to_string();
        let table = BOARDS.iter().find(|(sum, _)| *sum == sha1).map(|&(_, mapper)| mapper);
        let codemasters = codemasters_header(file);
        let mapper = forced.or(table).unwrap_or(if codemasters {
            Mapper::Codemasters
        } else {
            Mapper::Sega
        });
        let mask = file.len().next_power_of_two() - 1;
        // Pad to at least max(mask + 1, 0x400) with $FF so Sega's fixed 1 KB vector reads and
        // power-of-two masked ROM reads never need fallback bounds checks.
        let padded_len = (mask + 1).max(0x400);
        let mut rom = Vec::with_capacity(padded_len);
        rom.extend_from_slice(file);
        rom.resize(padded_len, 0xFF);
        let mut cartridge = Self {
            rom,
            mask,
            mapper,
            guessed: forced.is_none() && table.is_none() && !codemasters,
            registers: [0; 6],
            windows: [Source::Rom(0); 6],
            reversed: [false; 6],
            has_reversed: false,
            ram: vec![0; RAM_SIZE],
            ram_used: false,
            made: made(file),
            sha1,
        };
        cartridge.power_on();
        Ok(cartridge)
    }

    /// The banks at power on: 0, 1 and 2 for Sega's, as the 315-5235 has them (the others are
    /// "thought to be undefined", so we take the same); 0, 1, 0 for Codemasters'; banks in order for
    /// the others (guess).
    fn power_on(&mut self) {
        self.registers = match self.mapper {
            Mapper::Sega | Mapper::Korean => [0, 0, 1, 2, 0, 0],
            Mapper::Codemasters => [0, 1, 0, 0, 0, 0],
            Mapper::Msx | Mapper::Nemesis | Mapper::Janggun => [0, 1, 2, 3, 0, 0],
        };
        self.map();
    }

    /// Which mapper it has.
    #[must_use]
    pub fn mapper(&self) -> Mapper {
        self.mapper
    }

    /// The SHA-1 of its data in lower case: what names it in results.
    #[must_use]
    pub fn sha1(&self) -> &str {
        &self.sha1
    }

    /// Which console its header is for, if it has a header with a region code.
    #[must_use]
    pub fn made(&self) -> Option<Made> {
        self.made
    }

    /// Sets the windows from the registers.
    fn map(&mut self) {
        let bank16 = |bank: u8| Source::Rom(usize::from(bank) * 0x4000);
        let bank8 = |bank: u8| Source::Rom(usize::from(bank) * 0x2000);
        let halves = |source: Source| match source {
            Source::Rom(at) => [Source::Rom(at), Source::Rom(at + 0x2000)],
            Source::Ram(at) => [Source::Ram(at), Source::Ram(at + 0x2000)],
        };
        let r = self.registers;
        let mut slots = [Source::Rom(0); 6];
        match self.mapper {
            Mapper::Sega => {
                // $FFFC bits 1-0 add to every bank: 0, $18, $10 or $08 (SMS Power!, "Mappers").
                let shift = [0u8, 0x18, 0x10, 0x08][usize::from(r[0] & 3)];
                for slot in 0..3 {
                    let pair = halves(bank16(r[slot + 1].wrapping_add(shift)));
                    slots[slot * 2..slot * 2 + 2].copy_from_slice(&pair);
                }
                // Bit 3: RAM in slot 2, the 16 KB bank that bit 2 chooses.
                if r[0] & 0x08 != 0 {
                    let pair = halves(Source::Ram(usize::from(r[0] >> 2 & 1) * 0x4000));
                    slots[4..6].copy_from_slice(&pair);
                }
            }
            Mapper::Codemasters => {
                for slot in 0..3 {
                    let pair = halves(bank16(r[slot] & 0x7F));
                    slots[slot * 2..slot * 2 + 2].copy_from_slice(&pair);
                }
                // A bank written to $4000 with bit 7 set puts 8 KB of RAM at $A000.
                if r[1] & 0x80 != 0 {
                    slots[5] = Source::Ram(0);
                }
            }
            Mapper::Korean => {
                slots[..4].copy_from_slice(&[bank8(0), bank8(1), bank8(2), bank8(3)]);
                slots[4..6].copy_from_slice(&halves(bank16(r[3])));
            }
            Mapper::Msx | Mapper::Nemesis => {
                slots[0] = bank8(0);
                slots[1] = bank8(1);
                // $0002 for $4000, $0003 for $6000, $0000 for $8000, $0001 for $A000.
                slots[2] = bank8(r[2]);
                slots[3] = bank8(r[3]);
                slots[4] = bank8(r[0]);
                slots[5] = bank8(r[1]);
                if self.mapper == Mapper::Nemesis {
                    let last = (self.mask + 1) / 0x2000 - 1;
                    slots[0] = Source::Rom(last * 0x2000);
                    slots[1] = bank8(1);
                }
            }
            Mapper::Janggun => {
                slots[0] = bank8(0);
                slots[1] = bank8(1);
                for (window, &bank) in r[..4].iter().enumerate() {
                    slots[window + 2] = bank8(bank & 0x3F);
                    self.reversed[window + 2] = bank & 0x40 != 0;
                }
            }
        }
        self.windows = slots;
        self.has_reversed = self.reversed.iter().any(|&r| r);
    }

    /// A read from $0000 to $BFFF.
    #[inline]
    #[must_use]
    pub fn read(&self, address: u16) -> u8 {
        let at = usize::from(address);
        // Sega's mapper keeps the first 1 KB as bank 0, for the Z80's vectors.
        if self.mapper == Mapper::Sega && at < 0x400 {
            return self.rom[at];
        }
        let window = at >> 13;
        let value = match self.windows[window] {
            Source::Rom(from) => self.rom[(from + (at & 0x1FFF)) & self.mask],
            Source::Ram(from) => self.ram[(from + (at & 0x1FFF)) & (RAM_SIZE - 1)],
        };
        if self.has_reversed && self.reversed[window] { value.reverse_bits() } else { value }
    }

    /// A write from $0000 to $BFFF: to RAM where it is, or to a mapper's register.
    pub fn write(&mut self, address: u16, value: u8) {
        let at = usize::from(address);
        if self.guessed {
            self.mapper = match at {
                0x0000..=0x0003 => Mapper::Msx,
                0x4000 | 0x8000 => Mapper::Codemasters,
                0xA000 => Mapper::Korean,
                _ => self.mapper,
            };
            if self.mapper != Mapper::Sega {
                self.guessed = false;
                self.power_on();
            }
        }
        if let Source::Ram(from) = self.windows[at >> 13] {
            self.ram[(from + (at & 0x1FFF)) & (RAM_SIZE - 1)] = value;
            self.ram_used = true;
            return;
        }
        let register = match (self.mapper, at) {
            (Mapper::Codemasters, _) => Some(at >> 14),
            (Mapper::Korean, 0xA000) => Some(3),
            (Mapper::Msx | Mapper::Nemesis, 0x0000..=0x0003) => Some(at),
            (Mapper::Janggun, 0x4000 | 0x6000 | 0x8000 | 0xA000) => Some((at >> 13) - 2),
            _ => None,
        };
        if let Some(register) = register {
            self.registers[register] = value;
            self.map();
        }
    }

    /// A write to $FFFC-$FFFF, which also goes to the console's RAM: Sega's registers, and Janggun's
    /// 16 KB banks at $FFFE and $FFFF.
    pub fn write_high(&mut self, address: u16, value: u8) {
        match (self.mapper, address) {
            (Mapper::Sega, 0xFFFC..=0xFFFF) => {
                self.guessed = false;
                self.registers[usize::from(address - 0xFFFC)] = value;
                if value & 0x08 != 0 && address == 0xFFFC {
                    self.ram_used = true;
                }
                self.map();
            }
            (Mapper::Janggun, 0xFFFE | 0xFFFF) => {
                let window = if address == 0xFFFE { 0 } else { 2 };
                self.registers[window] = value.wrapping_mul(2) & 0x3F | value & 0x40;
                self.registers[window + 1] =
                    value.wrapping_mul(2).wrapping_add(1) & 0x3F | value & 0x40;
                self.map();
            }
            _ => {}
        }
    }

    /// The RAM, as a save, once the game has used it.
    #[must_use]
    pub fn battery(&self) -> Option<&[u8]> {
        self.ram_used.then_some(&self.ram[..])
    }

    /// Puts back a save.
    pub fn load_battery(&mut self, kept: &[u8]) -> bool {
        if kept.len() != RAM_SIZE {
            return false;
        }
        self.ram.copy_from_slice(kept);
        self.ram_used = true;
        true
    }
}

state_enum!(Mapper { Sega, Codemasters, Korean, Msx, Nemesis, Janggun });

impl Stateful for Cartridge {
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"CART", 1, |io, _| {
            self.mapper.state(io);
            self.guessed.state(io);
            self.registers.state(io);
            self.ram.state(io);
            self.ram_used.state(io);
        });
        self.map();
    }
}

/// Codemasters' header at $7FE0: the number of 16 KB banks, a date, and a checksum at $7FE6 whose
/// complement is at $7FE8 (SMS Power!'s "Codemasters Header"). Banks from 8 to 32 and a sum and
/// complement that add up to $10000 say that it is there (the test that the survey found described
/// for a flash cartridge's loader).
fn codemasters_header(rom: &[u8]) -> bool {
    let Some(header) = rom.get(0x7FE0..0x7FF0) else { return false };
    let word = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]);
    (8..=32).contains(&header[0]) && word(6).wrapping_add(word(8)) == 0 && word(6) != 0
}

/// "TMR SEGA" at $7FF0, $3FF0 or $1FF0, and the region code in the high four bits of its last byte
/// (SMS Power!'s "ROM Header").
fn made(rom: &[u8]) -> Option<Made> {
    let header = [0x7FF0, 0x3FF0, 0x1FF0]
        .into_iter()
        .find_map(|at| rom.get(at..at + 16).filter(|h| h.starts_with(b"TMR SEGA")))?;
    match header[15] >> 4 {
        3 => Some(Made::SmsJapan),
        4 => Some(Made::SmsExport),
        5 => Some(Made::GgJapan),
        6 | 7 => Some(Made::GgExport),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ROM whose every byte is its 16 KB bank's number.
    fn banks(count: usize) -> Vec<u8> {
        (0..count * 0x4000).map(|at| (at / 0x4000) as u8).collect()
    }

    #[test]
    fn sega_banks_start_in_order_and_follow_their_registers() {
        let mut cartridge = Cartridge::load(&banks(8)).unwrap();
        assert_eq!([0x0400, 0x4000, 0x8000].map(|a| cartridge.read(a)), [0, 1, 2]);
        cartridge.write_high(0xFFFF, 5);
        cartridge.write_high(0xFFFD, 3);
        assert_eq!([0x0000, 0x0400, 0x8000].map(|a| cartridge.read(a)), [0, 3, 5]);
    }

    #[test]
    fn sega_ram_is_in_slot_2_when_its_bit_is_set() {
        let mut cartridge = Cartridge::load(&banks(8)).unwrap();
        cartridge.write_high(0xFFFC, 0x08);
        cartridge.write(0x8123, 0x5A);
        assert_eq!(cartridge.read(0x8123), 0x5A);
        assert!(cartridge.battery().is_some());
        cartridge.write_high(0xFFFC, 0x00);
        assert_eq!(cartridge.read(0x8123), 2);
    }

    #[test]
    fn a_write_to_a000_makes_a_guessed_board_korean() {
        let mut cartridge = Cartridge::load(&banks(8)).unwrap();
        cartridge.write(0xA000, 6);
        assert_eq!(cartridge.mapper(), Mapper::Korean);
        assert_eq!([0x0000, 0x4000, 0x8000].map(|a| cartridge.read(a)), [0, 1, 6]);
    }

    #[test]
    fn a_write_to_8000_makes_a_guessed_board_codemasters() {
        let mut cartridge = Cartridge::load(&banks(8)).unwrap();
        cartridge.write(0x8000, 7);
        assert_eq!(cartridge.mapper(), Mapper::Codemasters);
        assert_eq!(cartridge.read(0x8000), 7);
    }

    #[test]
    fn codemasters_header_is_found() {
        let mut rom = banks(8);
        rom[0x7FE0] = 8;
        rom[0x7FE6..0x7FEA].copy_from_slice(&[0x34, 0x12, 0xCC, 0xED]);
        assert_eq!(Cartridge::load(&rom).unwrap().mapper(), Mapper::Codemasters);
    }

    #[test]
    fn msx_registers_choose_8_kb_banks() {
        let mut cartridge = Cartridge::load(&banks(8)).unwrap();
        cartridge.write(0x0000, 9);
        assert_eq!(cartridge.mapper(), Mapper::Msx);
        // Bank 9 of 8 KB is the second half of 16 KB bank 4.
        assert_eq!(cartridge.read(0x8000), 4);
    }

    #[test]
    fn the_header_says_which_console() {
        let mut rom = banks(2);
        rom[0x7FF0..0x7FF8].copy_from_slice(b"TMR SEGA");
        rom[0x7FFF] = 0x6C;
        assert_eq!(Cartridge::load(&rom).unwrap().made(), Some(Made::GgExport));
        rom[0x7FFF] = 0x4C;
        assert_eq!(Cartridge::load(&rom).unwrap().made(), Some(Made::SmsExport));
    }

    #[test]
    fn non_power_of_two_and_tiny_roms_pad_with_ff_and_keep_sha1() {
        let raw = vec![0x42u8; 3 * 0x4000];
        let want_sha1 = sha1_smol::Sha1::from(&raw).digest().to_string();
        let mut cart = Cartridge::load(&raw).unwrap();
        assert_eq!(cart.sha1(), want_sha1);
        cart.write_high(0xFFFF, 3);
        assert_eq!(cart.read(0x8000), 0xFF);

        let tiny = vec![0x12, 0x34, 0x56];
        let cart_tiny = Cartridge::load(&tiny).unwrap();
        assert_eq!(cart_tiny.read(0), 0x12);
        assert_eq!(cart_tiny.read(2), 0x56);
        assert_eq!(cart_tiny.read(3), 0xFF);
        assert_eq!(cart_tiny.read(0x3FF), 0xFF);
    }

    #[test]
    fn janggun_bit_reversal_flag_tracks_reversed_windows() {
        let mut rom = banks(8);
        rom[0x8000] = 0b1011_0001;
        let mut cart = Cartridge::load_with_mapper(&rom, Some(Mapper::Janggun)).unwrap();
        cart.write(0x4000, 0x44); // 8 KB bank 4 (offset 0x8000) with bit 6 reverse
        assert_eq!(cart.read(0x4000), 0b1000_1101);
        cart.write(0x4000, 0x04);
        assert_eq!(cart.read(0x4000), 0b1011_0001);
    }
}
