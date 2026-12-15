//! The Master System, Mark III and Game Gear as a library.
//!
//! Every mode of the one binary (standalone, `--core`, the C API and libretro)
//! uses it through emuforge's own interface, and so do the lab and the tests.
//! The core has no window, sound device, gamepad, clock or file dialog: a mode
//! gives it input and shows what it makes. The same settings, game and input
//! give the same output on every machine.
//!
//! It is our own implementation from public documentation and tests (`ATTRIBUTION.md`). The chips
//! are crates that know no console: `forge-z80`, `forge-sn76489` and `forge-ym2413` (forge's), and
//! `chip-sms-vdp`. **No BIOS is used:** the console starts the cartridge itself, as `docs/hw/boot.md`
//! says.
#![forbid(unsafe_code)]

pub mod bus;
pub mod cartridge;
pub mod input;
pub mod lab;
pub mod paddle;
pub mod phaser;

use chip_sms_vdp::{LINE, Model, Vdp};
use forge_sn76489::{DIVIDER, Kind as PsgKind, Psg};
use forge_state::{StateIo, Stateful};
use forge_ym2413::{DIVIDER as FM_DIVIDER, Opll, Patches};
use forge_z80::Cpu;

pub use cartridge::{Cartridge, Error, Made, Mapper};
pub use chip_sms_vdp::{Picture, Video};
pub use input::Device;

use crate::bus::{Bus, VDP_CLOCKS};

/// Which console it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Console {
    /// The Master System outside Japan, with the 315-5124 and a reset button.
    #[default]
    MasterSystem,
    /// The Master System II: the 315-5246, and no reset button.
    MasterSystem2,
    /// The Japanese Master System: the 315-5124, a reset button and the YM2413 built in.
    MasterSystemJapan,
    /// The Mark III, with its FM Sound Unit.
    MarkIii,
    /// The Game Gear outside Japan.
    GameGear,
    /// The Japanese Game Gear.
    GameGearJapan,
}

impl Console {
    /// Whether it is Japanese, which games can see.
    #[must_use]
    pub fn japanese(self) -> bool {
        matches!(self, Self::MasterSystemJapan | Self::MarkIii | Self::GameGearJapan)
    }

    /// Whether it has a reset button that games read ($DD bit 4). The Master System II has none
    /// ("Peripheral Ports": the bit reads 1 where there is no button).
    #[must_use]
    pub fn reset_button(self) -> bool {
        matches!(self, Self::MasterSystem | Self::MasterSystemJapan | Self::MarkIii)
    }

    /// Whether it is a Game Gear.
    #[must_use]
    pub fn game_gear(self) -> bool {
        matches!(self, Self::GameGear | Self::GameGearJapan)
    }

    /// Whether it has the YM2413.
    #[must_use]
    pub fn fm(self) -> bool {
        matches!(self, Self::MasterSystemJapan | Self::MarkIii)
    }

    fn model(self) -> Model {
        match self {
            Self::MasterSystem | Self::MasterSystemJapan | Self::MarkIii => Model::Sms1,
            Self::MasterSystem2 => Model::Sms2,
            Self::GameGear | Self::GameGearJapan => Model::GameGear,
        }
    }

    /// The console that a cartridge's header is for. Without a region code: the Master System II,
    /// which shows every mode that games outside Japan use (our choice).
    #[must_use]
    pub fn for_cartridge(made: Option<Made>) -> Self {
        match made {
            Some(Made::SmsJapan) => Self::MasterSystemJapan,
            Some(Made::SmsExport) | None => Self::MasterSystem2,
            Some(Made::GgJapan) => Self::GameGearJapan,
            Some(Made::GgExport) => Self::GameGear,
        }
    }

    /// The console for a cartridge, when its file also says whether it is a Game Gear cartridge.
    /// A Game Gear cartridge is for the Game Gear whatever its header says, in the region that the
    /// header gives if it gives Japan. A Master System cartridge whose header is for the Game Gear is
    /// a Game Gear cartridge that runs in the Master System mode, as some do; so it is for the Game
    /// Gear too ([`Machine::load`] chooses the mode).
    #[must_use]
    pub fn for_file(made: Option<Made>, game_gear_file: Option<bool>) -> Self {
        let japan = matches!(made, Some(Made::SmsJapan | Made::GgJapan));
        match game_gear_file {
            Some(true) if japan => Self::GameGearJapan,
            Some(true) => Self::GameGear,
            _ => Self::for_cartridge(made),
        }
    }
}

/// One of the two eyes, for the 3-D glasses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    /// The left one: the glasses got 1 in bit 0.
    Left,
    /// The right one: the glasses got 0 in bit 0.
    Right,
}

/// What has to be the same for two runs to be the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Which console. Without one, the one that the cartridge's header is for.
    pub console: Option<Console>,
    /// NTSC or PAL. The Game Gear is always NTSC (guess: SURVEY, MacDonald was unsure that PAL ones
    /// exist).
    pub video: Video,
    /// What every byte of RAM holds when the console is turned on. No document says (guess: 0).
    pub ram_fill: u8,
    /// Whether the cartridge's file says that it is a Game Gear cartridge (a `.gg` file) or a Master
    /// System one (a `.sms` file). Many Game Gear cartridges' headers do not say so, and some whose
    /// headers are for the Game Gear run in its Master System mode, as their files say. Without
    /// it, the header decides.
    pub game_gear_file: Option<bool>,
    /// Optional YM2413 FM Sound Unit override (`None` = Auto from console, `Some(true)` = On,
    /// `Some(false)` = Off). Ignored on Game Gear.
    pub fm_sound: Option<bool>,
    /// Optional cartridge mapper override (`None` = Auto).
    pub mapper: Option<Mapper>,
}

/// The master clock in Hz: 53.693175 MHz on NTSC, 53.203424 MHz on PAL (SMS Power!'s "Clock Rate").
#[must_use]
pub fn master_clock(video: Video) -> f64 {
    match video {
        Video::Ntsc => 53_693_175.0,
        Video::Pal => 53_203_424.0,
    }
}

/// What port $3E holds when a game starts: the cartridge slot, the RAM and the I/O chip on, the
/// rest off (`docs/hw/boot.md`). The BIOS leaves its last value at $C000 (MacDonald, smstech §6).
/// Bits 1 and 0 are unknown ("Port3E"): guess 1.
const BOOT_MEMORY_CONTROL: u8 = 0b1010_1011;

/// The built-in instruments of the YM2413: the part that is ported (`forge-opll-patches`). Its three
/// rhythm instruments are the VRC7's, a guess (`docs/status.md`).
const PATCHES: &Patches = &forge_opll_patches::YM2413;

/// How much louder the FM chip is mixed than `forge-ym2413` makes it. The balance on a Japanese Master
/// System is not measured. With 8, the same game's music peaks about as high on FM as on the PSG
/// (Phantasy Star, Ys and Tensai Bakabon from Japan: about 9,000 against 11,000 to 12,000, with
/// `msemu-dev`). Our choice, until somebody measures it. A louder sum is clipped.
const FM_GAIN: i64 = 8;

/// A console that is on, with a game.
///
/// The same game, settings and buttons always give the same pictures and sound.
#[derive(Clone, Debug)]
pub struct Machine {
    cpu: Cpu,
    bus: Bus,
    settings: Settings,
    console: Console,
    /// Whether Start or pause was held in the last frame: the button makes an edge on `/NMI`.
    start_held: bool,
    /// The sound of the last frame, made from both chips.
    mixed: Vec<i16>,
    /// When `true`, [`Machine::sound`] returns `self.bus.psg.samples()` directly without copying.
    direct_psg: bool,
    /// Optional FM mix volume percentage (`100` = stock balance, skipped from savestates).
    fm_volume: u16,
    /// Optional PSG mix volume percentage (`100` = stock balance, skipped from savestates).
    psg_volume: u16,
}

impl Machine {
    /// Turns the console on with a game's file.
    ///
    /// # Errors
    /// The file is no cartridge.
    pub fn load(file: &[u8], settings: &Settings) -> Result<Self, Error> {
        let cartridge = Cartridge::load_with_mapper(file, settings.mapper)?;
        let made = cartridge.made();
        let console = settings.console.unwrap_or(Console::for_file(made, settings.game_gear_file));
        let video = if console.game_gear() { Video::Ntsc } else { settings.video };
        let mut vdp = Vdp::new(console.model(), video);
        // A Game Gear with a Master System cartridge runs in its Master System mode: the cartridge
        // decides it by a pin (the Game Gear's adapter grounds it; SMS Power!'s "Game Gear LCD" and
        // the VDP's page). A ROM's file says which kind of cartridge it was, when it says (a `.sms`
        // file is a Master System cartridge); without that, the header's region code (our choice).
        let sms_mode = console.game_gear()
            && settings
                .game_gear_file
                .map_or(matches!(made, Some(Made::SmsJapan | Made::SmsExport)), |gg| !gg);
        vdp.set_sms_mode(sms_mode);
        let fm_enabled = if console.game_gear() {
            false
        } else {
            settings.fm_sound.unwrap_or_else(|| console.fm())
        };
        let mut bus = Bus {
            kind: console,
            cartridge,
            ram: [settings.ram_fill; 0x2000],
            vdp,
            psg: Psg::new(PsgKind::Sega),
            fm: fm_enabled.then(|| Opll::new(PATCHES)),
            ports: input::Ports::default(),
            sensed: 0,
            sampled: [128; 2],
            glasses: None,
            memory_control: BOOT_MEMORY_CONTROL,
            audio_control: 0,
            // MacDonald's power-on values of ports $01 to $05 (SURVEY, section 4).
            link: [0x7F, 0xFF, 0x00, 0xFF, 0x00],
            gg_mode: console.game_gear() && !sms_mode,
        };
        bus.ram[0] = BOOT_MEMORY_CONTROL;
        let mixed = Vec::with_capacity(forge_sn76489::ROOM * 2);
        let settings = Settings { video, ..*settings };
        Ok(Self {
            cpu: Cpu::new(),
            bus,
            settings,
            console,
            start_held: false,
            mixed,
            direct_psg: false,
            fm_volume: 100,
            psg_volume: 100,
        })
    }

    /// The cartridge.
    #[must_use]
    pub fn cartridge(&self) -> &Cartridge {
        &self.bus.cartridge
    }

    /// Which console it is.
    #[must_use]
    pub fn console(&self) -> Console {
        self.console
    }

    /// The settings it was turned on with (with the video that it has).
    #[must_use]
    pub fn settings(&self) -> Settings {
        self.settings
    }

    /// Runs until the next picture is finished, at the start of V-blank. The buttons of both pads
    /// are as in [`input::button`]. The sound is what is made from now until then.
    pub fn run_frame(&mut self, held: [u16; 2]) {
        self.bus.psg.clear();
        if let Some(fm) = &mut self.bus.fm {
            fm.clear();
        }
        self.bus.ports.set(held);
        // The Master System's pause button is on `/NMI` ("Pause Button"). The Game Gear's Start is
        // read at port $00 in its own mode, and is pause in its Master System mode ("Start Button").
        let start = self.bus.ports.start();
        if start && !self.start_held && !self.bus.gg_mode {
            self.cpu.nmi();
        }
        self.start_held = start;
        let until = self.bus.vdp.frame_end().div_ceil(VDP_CLOCKS);
        self.cpu.run(&mut self.bus, until);
        let now = self.cpu.cycles();
        // Before the aim can change for the next frame.
        self.bus.sense(now * VDP_CLOCKS);
        self.bus.vdp.run_to(now * VDP_CLOCKS);
        self.bus.psg.run_to(now);
        if let Some(fm) = &mut self.bus.fm {
            fm.run_to(now);
        }
        self.mix();
    }

    /// Puts the FM sound, made every 72 clocks, onto the PSG's samples, made every 80, by straight
    /// lines between its samples (our design). Port $F2 says which are heard: $00 the PSG, $01 the
    /// FM, $02 neither and $03 both ("Audio Control Port"), so the PSG is heard when its two bits
    /// are the same. The Mark III keeps only bit 0 (`Bus::output`).
    fn mix(&mut self) {
        self.mixed.clear();
        self.direct_psg = false;
        let control = self.bus.audio_control;
        let psg_on = self.bus.fm.is_none() || control & 1 == control >> 1 & 1;
        let fm = self.bus.fm.as_ref().filter(|_| control & 0x01 != 0).map(Opll::samples);
        let custom_vol = self.fm_volume != 100 || self.psg_volume != 100;

        if fm.is_none() {
            if psg_on && !custom_vol {
                self.direct_psg = true;
                return;
            }
            let pairs = self.bus.psg.samples().as_chunks::<2>().0;
            if !psg_on {
                self.mixed.resize(pairs.len() * 2, 0);
                return;
            }
            let psg_vol = i32::from(self.psg_volume);
            for pair in pairs {
                for &side in pair {
                    let psg = i32::from(side) * psg_vol / 100;
                    self.mixed.push(psg.clamp(i16::MIN.into(), i16::MAX.into()) as i16);
                }
            }
            return;
        }

        let fm = fm.expect("checked above");
        let fm_vol = i32::from(self.fm_volume);
        let psg_vol = i32::from(self.psg_volume);
        let mut index = 0usize;
        let mut part = 0u64;
        for pair in self.bus.psg.samples().as_chunks::<2>().0 {
            let a = i64::from(fm.get(index).copied().unwrap_or(0));
            let b = i64::from(fm.get(index + 1).copied().unwrap_or(a as i16));
            let mut fm_sample =
                ((a + (b - a) * (part as i64) / FM_DIVIDER as i64) * FM_GAIN) as i32;
            part += DIVIDER;
            while part >= FM_DIVIDER {
                part -= FM_DIVIDER;
                index += 1;
            }
            if custom_vol {
                fm_sample = fm_sample * fm_vol / 100;
            }
            for &side in pair {
                let mut psg = if psg_on { i32::from(side) } else { 0 };
                if custom_vol {
                    psg = psg * psg_vol / 100;
                }
                self.mixed.push((psg + fm_sample).clamp(i16::MIN.into(), i16::MAX.into()) as i16);
            }
        }
    }

    /// Sets FM and PSG mix percentages (100 = stock hardware balance).
    pub fn set_audio_volumes(&mut self, fm_percent: u16, psg_percent: u16) {
        self.fm_volume = fm_percent;
        self.psg_volume = psg_percent;
    }

    /// Lifts or restores the VDP's per-scanline sprite limit.
    pub fn set_no_sprite_limit(&mut self, enabled: bool) {
        self.bus.vdp.set_no_sprite_limit(enabled);
    }

    /// Whether the YM2413 FM Sound Unit is active on this machine.
    #[must_use]
    pub fn has_fm(&self) -> bool {
        self.bus.fm.is_some()
    }

    /// Plugs a device into a controller port: 0 for port A (player 1's), 1 for port B. It can be
    /// done at any time, as on the console. The Game Gear has no controller ports, and ignores
    /// it.
    pub fn plug(&mut self, port: usize, device: Device) {
        self.bus.ports.devices[port] = device;
    }

    /// What is plugged into a controller port.
    #[must_use]
    pub fn plugged(&self, port: usize) -> Device {
        self.bus.ports.devices[port]
    }

    /// Where a port's Light Phaser points in the frames that are run next: a dot of the picture
    /// that [`Machine::picture`] gives, or none (away from the screen). Its trigger is the port's
    /// button 1 ([`input::button::ONE`]).
    pub fn aim(&mut self, port: usize, dot: Option<(i32, i32)>) {
        let on = |(x, y): (i32, i32)| Some((u16::try_from(x).ok()?, u16::try_from(y).ok()?));
        let width = chip_sms_vdp::WIDTH as u16;
        self.bus.ports.aim[port] = dot.and_then(on).filter(|&(x, _)| x < width);
    }

    /// Where a port's paddle knob is in the frames that are run next: 0 all the way anticlockwise,
    /// 255 all the way clockwise. Its button is the port's button 1 ([`input::button::ONE`]).
    pub fn turn(&mut self, port: usize, knob: u8) {
        self.bus.ports.knob[port] = knob;
    }

    /// Which eye the 3-D glasses would let see the last picture, if the game has written to them
    /// ($FFF8, "3D Glasses"): what was written last when the picture was finished. A game that
    /// uses them shows each eye's picture in turn. Nothing shows whether glasses are there, so a
    /// game that has written there is seen as one that uses them.
    #[must_use]
    pub fn eye(&self) -> Option<Eye> {
        self.bus.glasses.map(|left| if left { Eye::Left } else { Eye::Right })
    }

    /// The last picture, as colours `0x0BGR` with four bits each.
    #[must_use]
    pub fn picture(&self) -> Picture<'_> {
        self.bus.vdp.picture()
    }

    /// The full 256-pixel-wide active VDP picture (revealing the extended 256x192 area on Game Gear).
    #[must_use]
    pub fn extended_picture(&self) -> Picture<'_> {
        self.bus.vdp.full_picture()
    }

    /// The sound of the last frame: left and right in turn.
    #[must_use]
    pub fn sound(&self) -> &[i16] {
        if self.direct_psg {
            let s = self.bus.psg.samples();
            &s[..s.len() & !1]
        } else {
            &self.mixed
        }
    }

    /// Samples of sound a second, for each side: the master clock over 15, over [`DIVIDER`].
    #[must_use]
    pub fn sound_rate(&self) -> f64 {
        master_clock(self.settings.video) / 15.0 / DIVIDER as f64
    }

    /// Frames a second: the VDP's clock (the master clock over 5) over a frame's input clocks.
    #[must_use]
    pub fn frame_rate(&self) -> f64 {
        master_clock(self.settings.video) / 5.0 / (LINE * self.bus.vdp.lines()) as f64
    }

    /// The console's 8 KB of RAM, for tools that compare runs.
    #[must_use]
    pub fn ram(&self) -> &[u8] {
        &self.bus.ram
    }

    /// Mutable slice to the console's 8 KB of RAM, for front ends and memory tools.
    #[must_use]
    pub fn ram_mut(&mut self) -> &mut [u8] {
        &mut self.bus.ram
    }

    /// The game's saves, once it has used the cartridge's RAM.
    #[must_use]
    pub fn battery(&self) -> Option<&[u8]> {
        self.bus.cartridge.battery()
    }

    /// Puts back the game's saves.
    pub fn load_battery(&mut self, kept: &[u8]) -> bool {
        self.bus.cartridge.load_battery(kept)
    }

    /// The whole state.
    pub fn save_state(&mut self) -> Vec<u8> {
        let mut io = StateIo::save();
        self.state(&mut io);
        io.into_bytes()
    }

    /// Goes on from a state of the same game. One that cannot be used changes nothing.
    ///
    /// # Errors
    /// Why it cannot be used.
    pub fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        if forge_state::check(state)? != [*b"MSCO"] {
            return Err("this is not a state of this console".into());
        }
        let mut loaded = self.clone();
        let mut io = StateIo::load(state.to_vec());
        loaded.state(&mut io);
        if let Some(why) = io.failed() {
            return Err(why.to_owned());
        }
        *self = loaded;
        Ok(())
    }
}

impl Stateful for Machine {
    fn state(&mut self, io: &mut StateIo) {
        if io.loading() {
            self.direct_psg = false;
            self.mixed.clear();
        }
        io.section(*b"MSCO", 1, |io, _| {
            self.cpu.state(io);
            self.bus.state(io);
            self.start_held.state(io);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The layout of what the bus keeps after its chips: whether there is FM, ports $3F, $3E and
    /// $F2, the five link ports, then (from version 2) the time that the Light Phasers were
    /// looked at to, the export paddles' two reads and the glasses' option of one byte. The machine
    /// keeps whether Start was held after the bus. The chips' own sections record theirs.
    #[test]
    fn the_bus_s_state_is_version_2_and_ends_with_the_ports_and_the_glasses() {
        let mut machine = Machine::load(&[0; 0x8000], &Settings::default()).expect("it loads");
        let mut io = StateIo::probe();
        machine.state(&mut io);
        let shape = io.shape();
        assert!(shape.starts_with("MSCOv1{") && shape.contains("MSBSv2{"), "{}", &shape[..40]);
        assert!(shape.ends_with("}1,1,1,1,1,1,1,1,1,8,1,1,opt(1,)}1,}"));
    }

    #[test]
    fn a_cartridge_s_file_says_which_kind_it_is_and_the_header_says_the_region() {
        use Made::{GgExport, GgJapan, SmsExport, SmsJapan};
        assert_eq!(Console::for_file(Some(SmsExport), Some(true)), Console::GameGear);
        assert_eq!(Console::for_file(Some(SmsJapan), Some(true)), Console::GameGearJapan);
        assert_eq!(Console::for_file(None, Some(true)), Console::GameGear);
        // A Game Gear cartridge kept as a `.sms` file: a Game Gear, in its Master System mode.
        assert_eq!(Console::for_file(Some(GgExport), Some(false)), Console::GameGear);
        assert_eq!(Console::for_file(Some(GgJapan), None), Console::GameGearJapan);
        assert_eq!(Console::for_file(Some(SmsExport), None), Console::MasterSystem2);
    }

    #[test]
    fn bresenham_fm_stepping_matches_exact_division_over_full_frame() {
        let mut index = 0usize;
        let mut part = 0u64;
        for at in 0..2000u64 {
            let time = at * DIVIDER;
            assert_eq!(index, (time / FM_DIVIDER) as usize, "at={at}");
            assert_eq!(part, time % FM_DIVIDER, "at={at}");
            part += DIVIDER;
            while part >= FM_DIVIDER {
                part -= FM_DIVIDER;
                index += 1;
            }
        }
    }

    #[test]
    fn fm_off_mix_returns_psg_samples_directly_and_resets_on_load_state() {
        let mut machine = Machine::load(&[0; 0x8000], &Settings::default()).expect("loads");
        machine.run_frame([0, 0]);
        assert!(machine.direct_psg);
        assert_eq!(machine.sound(), machine.bus.psg.samples());

        let state = machine.save_state();
        machine.load_state(&state).expect("reloads");
        assert!(!machine.direct_psg);
        assert!(machine.sound().is_empty());
    }
}
