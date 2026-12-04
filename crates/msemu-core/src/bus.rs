//! What the Z80 sees: memory, the ports, and the `/INT` line.
//!
//! Every access comes with the Z80 cycle it is in, and the chip that it reaches is caught up to
//! that cycle first (`docs/architecture.md`). The VDP counts three of its input clocks for each Z80
//! cycle (the master clock over 5 and over 15), and the sound chips one.

use chip_sms_vdp::Vdp;
use chip_sn76489::Psg;
use chip_ym2413::Opll;
use forge_state::{StateIo, Stateful};

use crate::Console as Kind;
use crate::cartridge::Cartridge;
use crate::input::Pads;

/// VDP input clocks in a Z80 cycle.
pub const VDP_CLOCKS: u64 = 3;

/// What nothing answers with (guess: the pull-ups' $FF; SMS Power!'s "I/O port map" gives "open
/// bus" on the first Master System and $FF on the second).
const OPEN_BUS: u8 = 0xFF;

/// The console without its CPU.
#[derive(Clone, Debug)]
pub struct Bus {
    pub(crate) kind: Kind,
    pub(crate) cartridge: Cartridge,
    /// 8 KB from $C000, seen again from $E000 ("Mappers": the fourth slot).
    pub(crate) ram: [u8; 0x2000],
    pub(crate) vdp: Vdp,
    pub(crate) psg: Psg,
    /// The YM2413, on consoles that have one.
    pub(crate) fm: Option<Opll>,
    pub(crate) pads: Pads,
    /// Port $3E: which parts are on, low for on ("Port3E").
    pub(crate) memory_control: u8,
    /// Port $F2, which says which sound chips are heard ("Audio Control Port", `Machine::mix`).
    pub(crate) audio_control: u8,
    /// The Game Gear's ports $01 to $05 (its link port), which keep what is written.
    pub(crate) link: [u8; 5],
    /// A Game Gear in its own mode, and not in its Master System mode.
    pub(crate) gg_mode: bool,
}

impl Bus {
    /// Whether the I/O chip answers (port $3E bit 2 low).
    fn io(&self) -> bool {
        self.memory_control & 0x04 == 0
    }

    fn memory(&self, address: u16) -> u8 {
        if address < 0xC000 {
            // Bit 6 low: the cartridge slot is on.
            if self.memory_control & 0x40 != 0 && !self.gg_mode {
                return OPEN_BUS;
            }
            return self.cartridge.read(address);
        }
        if self.memory_control & 0x10 != 0 && !self.gg_mode {
            return OPEN_BUS;
        }
        self.ram[usize::from(address) & 0x1FFF]
    }

    fn input_gg(&mut self, port: u8) -> Option<u8> {
        match port {
            // Bit 7 Start (low pressed), bit 6 the region (0 in Japan) ("Start Button", "Region
            // Detection"). The other bits read 0 (guess).
            0x00 => {
                let japan = self.kind.japanese();
                Some(u8::from(!self.pads.start()) << 7 | u8::from(!japan) << 6)
            }
            0x01..=0x05 => Some(self.link[usize::from(port - 1)]),
            0x06 => Some(OPEN_BUS),
            _ => None,
        }
    }
}

impl chip_z80::Bus for Bus {
    fn read(&mut self, address: u16, _at: u64) -> u8 {
        self.memory(address)
    }

    fn write(&mut self, address: u16, value: u8, _at: u64) {
        if address < 0xC000 {
            self.cartridge.write(address, value);
            return;
        }
        self.ram[usize::from(address) & 0x1FFF] = value;
        if address >= 0xFFFC {
            self.cartridge.write_high(address, value);
        }
    }

    /// Ports are told apart by A7, A6 and A0 ("I/O port map", "Peripheral Ports").
    fn input(&mut self, port: u16, at: u64) -> u8 {
        let port = port as u8;
        if self.gg_mode
            && let Some(value) = self.input_gg(port)
        {
            return value;
        }
        match (port >> 6, port & 1) {
            (1, 0) => self.vdp.v_counter(at * VDP_CLOCKS),
            (1, _) => self.vdp.h_counter(at * VDP_CLOCKS),
            (2, 0) => self.vdp.read_data(at * VDP_CLOCKS),
            (2, _) => self.vdp.read_status(at * VDP_CLOCKS),
            // The Game Gear has its pads at $C0/$DC and $C1/$DD only.
            (3, _) if self.gg_mode && !matches!(port, 0xC0 | 0xC1 | 0xDC | 0xDD) => OPEN_BUS,
            // With the I/O chip off, $F2 reads the audio control back where there is FM, which is
            // how games find it ("Audio Control Port"; its bits 7 to 5 are a counter that is not
            // here: guess 0).
            (3, _) if port == 0xF2 && self.fm.is_some() && !self.io() => self.audio_control & 0x03,
            (3, _) if !self.io() => OPEN_BUS,
            (3, 0) => self.pads.dc(),
            (3, _) => self.pads.dd(self.kind.reset_button(), self.kind.japanese()),
            _ => OPEN_BUS,
        }
    }

    fn output(&mut self, port: u16, value: u8, at: u64) -> u32 {
        let port = port as u8;
        if self.gg_mode && port <= 0x06 {
            match port {
                0x01..=0x05 => self.link[usize::from(port - 1)] = value,
                0x06 => self.psg.stereo(value, at),
                _ => {}
            }
            return 0;
        }
        match (port >> 6, port & 1) {
            (0, 0) if !self.gg_mode => self.memory_control = value,
            (0, _) => {
                // A TH line that goes from high to low as an output latches the H counter
                // ("Peripheral Ports"; FluBBa's VDP Test readme).
                let before = self.pads.control;
                let fell = |direction: u8, level: u8| {
                    value & direction == 0 && before & level != 0 && value & level == 0
                };
                if fell(0x02, 0x20) || fell(0x08, 0x80) {
                    self.vdp.latch_h_counter(at * VDP_CLOCKS);
                }
                self.pads.control = value;
            }
            // Sega's sound chip has no READY (`chip-sn76489`).
            (1, _) => {
                self.psg.write(value, at);
            }
            (2, 0) => self.vdp.write_data(value, at * VDP_CLOCKS),
            (2, _) => self.vdp.write_control(value, at * VDP_CLOCKS),
            (3, _) => match (port, &mut self.fm) {
                (0xF0, Some(fm)) => fm.write_address(value, at),
                (0xF1, Some(fm)) => fm.write_data(value, at),
                (0xF2, Some(_)) => {
                    // On the Mark III, FM and PSG are one or the other ("Audio Control Port").
                    let value =
                        if self.kind == Kind::MarkIii { value & 0x01 } else { value & 0x03 };
                    self.audio_control = value;
                }
                _ => {}
            },
            _ => {}
        }
        0
    }

    fn int(&mut self, at: u64) -> bool {
        self.vdp.int(at * VDP_CLOCKS)
    }

    fn next_interrupt(&mut self, at: u64) -> u64 {
        let next = self.vdp.next_int(at * VDP_CLOCKS);
        if next == u64::MAX { next } else { next.div_ceil(VDP_CLOCKS) }
    }
}

impl Stateful for Bus {
    fn state(&mut self, io: &mut StateIo) {
        io.section(*b"MSBS", 1, |io, _| {
            self.ram.state(io);
            self.cartridge.state(io);
            self.vdp.state(io);
            self.psg.state(io);
            let mut has_fm = self.fm.is_some();
            has_fm.state(io);
            if let Some(fm) = &mut self.fm {
                fm.state(io);
            }
            self.pads.control.state(io);
            self.memory_control.state(io);
            self.audio_control.state(io);
            self.link.state(io);
        });
    }
}
