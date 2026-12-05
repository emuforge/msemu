//! What the Z80 sees: memory, the ports, and the `/INT` line.
//!
//! Every access comes with the Z80 cycle it is in, and the chip that it reaches is caught up to
//! that cycle first (`docs/architecture.md`). The VDP counts three of its input clocks for each Z80
//! cycle (the master clock over 5 and over 15), and the sound chips one.

use chip_sms_vdp::Vdp;
use forge_sn76489::Psg;
use forge_state::{StateIo, Stateful};
use forge_ym2413::Opll;

use crate::Console as Kind;
use crate::cartridge::Cartridge;
use crate::input::{Device, IDLE, Lines, Ports, TH, pad_lines};
use crate::{paddle, phaser};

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
    pub(crate) ports: Ports,
    /// The time, in VDP clocks, up to which the Light Phasers' falling edges on TH have latched
    /// the H counter (`Bus::sense`).
    pub(crate) sensed: u64,
    /// What each export paddle read of its knob when TH last fell (`crate::paddle`).
    pub(crate) sampled: [u8; 2],
    /// What was last written for the 3-D glasses at $FFF8 to $FFFB: bit 0, 1 for the left eye's
    /// shutter open and 0 for the right one's ("3D Glasses"). None until a game writes there.
    pub(crate) glasses: Option<bool>,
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
    /// What is plugged into a port, as the console sees it. The Game Gear has no controller ports:
    /// its $DC and $DD are its own buttons ("Peripheral Ports").
    fn device(&self, port: usize) -> Device {
        if self.kind.game_gear() { Device::Pad } else { self.ports.devices[port] }
    }

    /// Where a port's Light Phaser points, while its sensor can pull TH low: TH is an input, and
    /// the console is not a Mark III, whose ports have ground on that pin ("Peripheral Ports": "TH
    /// (Gnd on Mark III)").
    fn sensor(&self, port: usize) -> Option<(u16, u16)> {
        let connected = self.kind != Kind::MarkIii && !self.ports.th_is_output(port);
        self.ports.aim[port].filter(|_| connected && self.device(port) == Device::Phaser)
    }

    /// The dots that a Light Phaser's sensor can see: the picture that is being drawn, up to the
    /// beam, and the frame before below it (`Vdp::drawing`). The VDP is caught up before.
    fn screen(&self) -> chip_sms_vdp::Picture<'_> {
        self.vdp.drawing()
    }

    /// Whether any Light Phaser's sensor is connected.
    fn sensing(&self) -> bool {
        (0..2).any(|port| self.sensor(port).is_some())
    }

    /// The lines that each port's device drives at `at`, in VDP clocks.
    fn lines(&mut self, at: u64) -> [Lines; 2] {
        if self.sensing() {
            // The sensor sees the dots that the beam has drawn.
            self.vdp.run_to(at);
        }
        let frame = self.vdp.frame_length();
        std::array::from_fn(|port| {
            let held = self.ports.held[port];
            let button = held & crate::input::button::ONE != 0;
            match self.device(port) {
                Device::Pad => pad_lines(held),
                Device::Phaser => {
                    let lit = self
                        .sensor(port)
                        .is_some_and(|aim| phaser::lit(&self.screen(), aim, frame, at));
                    let trigger = if button { crate::input::TL } else { 0 };
                    IDLE & !trigger & !if lit { TH } else { 0 }
                }
                Device::Paddle => {
                    let high = paddle::high_half(at, self.vdp.video());
                    paddle::lines(self.ports.knob[port], high, button)
                }
                // TH chooses the four bits; an input reads high.
                Device::ExportPaddle => {
                    let high = !self.ports.th_is_output(port) || self.ports.th_level(port);
                    paddle::lines(self.sampled[port], high, button)
                }
            }
        })
    }

    /// Latches the H counter at the last time before `at` (in VDP clocks) that a Light Phaser's
    /// sensor pulled TH low, if that came after what was looked at before. It is called before
    /// anything that can see the latch or change what the sensors do: a read of the H counter, a
    /// write to port $3F, and the end of a frame, when the aim changes.
    pub(crate) fn sense(&mut self, at: u64) {
        let from = self.sensed;
        self.sensed = self.sensed.max(at);
        if at <= from || !self.sensing() {
            return;
        }
        self.vdp.run_to(at);
        let frame = self.vdp.frame_length();
        let picture = self.screen();
        let edge = (0..2)
            .filter_map(|port| phaser::last_edge(&picture, self.sensor(port)?, frame, from, at))
            .max();
        if let Some(edge) = edge {
            self.vdp.latch_h_counter(edge);
        }
    }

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
                Some(u8::from(!self.ports.start()) << 7 | u8::from(!japan) << 6)
            }
            0x01..=0x05 => Some(self.link[usize::from(port - 1)]),
            0x06 => Some(OPEN_BUS),
            _ => None,
        }
    }
}

impl forge_z80::Bus for Bus {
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
        } else if address >= 0xFFF8 {
            // The 3-D glasses watch the bus for a write to $FFF8, without its low two bits; the RAM
            // there is written too ("3D Glasses").
            self.glasses = Some(value & 1 != 0);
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
            (1, _) => {
                self.sense(at * VDP_CLOCKS);
                self.vdp.h_counter(at * VDP_CLOCKS)
            }
            (2, 0) => self.vdp.read_data(at * VDP_CLOCKS),
            (2, _) => self.vdp.read_status(at * VDP_CLOCKS),
            // The Game Gear has its pads at $C0/$DC and $C1/$DD only.
            (3, _) if self.gg_mode && !matches!(port, 0xC0 | 0xC1 | 0xDC | 0xDD) => OPEN_BUS,
            // With the I/O chip off, $F2 reads the audio control back where there is FM, which is
            // how games find it ("Audio Control Port"; its bits 7 to 5 are a counter that is not
            // here: guess 0).
            (3, _) if port == 0xF2 && self.fm.is_some() && !self.io() => self.audio_control & 0x03,
            // A Master System outside Japan, without FM, reads %10 in its low bits there ("Audio
            // Control Port"); the other bits are a guess.
            (3, _) if port == 0xF2 && !self.io() && !self.kind.japanese() && !self.gg_mode => 0xFE,
            (3, _) if !self.io() => OPEN_BUS,
            (3, 0) => {
                let lines = self.lines(at * VDP_CLOCKS);
                self.ports.dc(lines)
            }
            (3, _) => {
                let lines = self.lines(at * VDP_CLOCKS);
                self.ports.dd(lines, self.kind.reset_button(), self.kind.japanese())
            }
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
            // The Game Gear in its own mode has no port $3E ("Port3E": no effect there).
            (0, 0) => {
                if !self.gg_mode {
                    self.memory_control = value;
                }
            }
            // The Mark III has no port $3F: its TH pins are ground ("Peripheral Ports").
            (0, _) if self.kind == Kind::MarkIii => {}
            (0, _) => {
                self.sense(at * VDP_CLOCKS);
                // A TH line that port $3F takes from low to high latches the H counter; a line that
                // is an input counts as high. FluBBa's VDP Test readme ("setting the TH pin to 0 and
                // then 1 will latch") and its "HC change on TH 0->1" row; latching on the fall, or
                // on both, fails that row and "HCounter mirrors". The Light Phaser's sensor latches
                // on its own fall (`crate::phaser`).
                let before = self.ports.control;
                let th = |control: u8, direction: u8, level: u8| {
                    control & direction != 0 || control & level != 0
                };
                let rose = |direction: u8, level: u8| {
                    !th(before, direction, level) && th(value, direction, level)
                };
                if rose(0x02, 0x20) || rose(0x08, 0x80) {
                    self.vdp.latch_h_counter(at * VDP_CLOCKS);
                }
                // An export paddle reads its knob when TH falls as it sees it: an input is high
                // (raphnet's "DIY SMS/MarkIII paddle controller", `crate::paddle`).
                for port in 0..2 {
                    let high = |control: u8| {
                        control & (0x02 << (2 * port)) != 0 || control & (0x20 << (2 * port)) != 0
                    };
                    if self.device(port) == Device::ExportPaddle && high(before) && !high(value) {
                        self.sampled[port] = self.ports.knob[port];
                    }
                }
                self.ports.control = value;
            }
            // Sega's sound chip has no READY (`forge-sn76489`).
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
        // Version 2 adds the Light Phasers' and the export paddles' state, and the glasses'.
        io.section(*b"MSBS", 2, |io, version| {
            self.ram.state(io);
            self.cartridge.state(io);
            self.vdp.state(io);
            self.psg.state(io);
            let mut has_fm = self.fm.is_some();
            has_fm.state(io);
            if let Some(fm) = &mut self.fm {
                fm.state(io);
            }
            self.ports.control.state(io);
            self.memory_control.state(io);
            self.audio_control.state(io);
            self.link.state(io);
            if version >= 2 {
                self.sensed.state(io);
                self.sampled.state(io);
                self.glasses.state(io);
            } else {
                self.sensed = 0;
                self.sampled = self.ports.knob;
                self.glasses = None;
            }
        });
    }
}
