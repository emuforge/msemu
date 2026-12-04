//! The Master System, Mark III and Game Gear as a library.
//!
//! Every mode of the one binary (standalone, `--core`, the C API and libretro)
//! uses it through emuforge's own interface, and so do the lab and the tests.
//! The core has no window, sound device, gamepad, clock or file dialog: a mode
//! gives it input and shows what it makes. The same settings, game and input
//! give the same output on every machine.
//!
//! It is our own implementation from public documentation and tests (`ATTRIBUTION.md`). The chips
//! are crates that know no console: `chip-z80` and `chip-sn76489` (sgemu's), `chip-sms-vdp` and
//! `chip-ym2413`. **No BIOS is used:** the console starts the cartridge itself, as `docs/hw/boot.md`
//! says.
#![forbid(unsafe_code)]

pub mod bus;
pub mod cartridge;
pub mod input;

use chip_sms_vdp::{LINE, Model, Picture, Vdp};
use chip_sn76489::{DIVIDER, Kind as PsgKind, Psg};
use chip_ym2413::{DIVIDER as FM_DIVIDER, Opll, Patches};
use chip_z80::Cpu;
use forge_state::{StateIo, Stateful};

pub use cartridge::{Cartridge, Error, Made, Mapper};
pub use chip_sms_vdp::Video;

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

/// The built-in instruments of the YM2413: the part that is ported (`opll-patches`). Its three
/// rhythm instruments are zero, so the rhythm is silent (`docs/status.md`).
const PATCHES: &Patches = &opll_patches::YM2413;

/// How much louder the FM chip is mixed than `chip-ym2413` makes it. The balance on a Japanese Master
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
}

impl Machine {
    /// Turns the console on with a game's file.
    ///
    /// # Errors
    /// The file is no cartridge.
    pub fn load(file: &[u8], settings: &Settings) -> Result<Self, Error> {
        let cartridge = Cartridge::load(file)?;
        let console = settings.console.unwrap_or(Console::for_cartridge(cartridge.made()));
        let video = if console.game_gear() { Video::Ntsc } else { settings.video };
        let mut vdp = Vdp::new(console.model(), video);
        // A Game Gear with a Master System cartridge runs in its Master System mode: the cartridge
        // says so by its header (the Game Gear's adapter grounds a pin; SMS Power!'s "Game Gear LCD"
        // and the VDP's page). Its header's region code is how we tell (our choice).
        let sms_mode = console.game_gear()
            && matches!(cartridge.made(), Some(Made::SmsJapan | Made::SmsExport));
        vdp.set_sms_mode(sms_mode);
        let mut bus = Bus {
            kind: console,
            cartridge,
            ram: [settings.ram_fill; 0x2000],
            vdp,
            psg: Psg::new(PsgKind::Sega),
            fm: console.fm().then(|| Opll::new(PATCHES)),
            pads: input::Pads::default(),
            memory_control: BOOT_MEMORY_CONTROL,
            audio_control: 0,
            // MacDonald's power-on values of ports $01 to $05 (SURVEY, section 4).
            link: [0x7F, 0xFF, 0x00, 0xFF, 0x00],
            gg_mode: console.game_gear() && !sms_mode,
        };
        bus.ram[0] = BOOT_MEMORY_CONTROL;
        let mixed = Vec::with_capacity(chip_sn76489::ROOM * 2);
        let settings = Settings { video, ..*settings };
        Ok(Self { cpu: Cpu::new(), bus, settings, console, start_held: false, mixed })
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
        self.bus.pads.set(held);
        // The Master System's pause button is on `/NMI` ("Pause Button"). The Game Gear's Start is
        // read at port $00 in its own mode, and is pause in its Master System mode ("Start Button").
        let start = self.bus.pads.start();
        if start && !self.start_held && !self.bus.gg_mode {
            self.cpu.nmi();
        }
        self.start_held = start;
        let until = self.bus.vdp.frame_end().div_ceil(VDP_CLOCKS);
        self.cpu.run(&mut self.bus, until);
        let now = self.cpu.cycles();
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
        let control = self.bus.audio_control;
        let psg_on = self.bus.fm.is_none() || control & 1 == control >> 1 & 1;
        let fm = self.bus.fm.as_ref().filter(|_| control & 0x01 != 0).map(Opll::samples);
        for (at, pair) in self.bus.psg.samples().as_chunks::<2>().0.iter().enumerate() {
            let fm = fm.map_or(0, |fm| {
                let time = at as u64 * DIVIDER;
                let (index, part) = ((time / FM_DIVIDER) as usize, (time % FM_DIVIDER) as i64);
                let a = i64::from(fm.get(index).copied().unwrap_or(0));
                let b = i64::from(fm.get(index + 1).copied().unwrap_or(a as i16));
                ((a + (b - a) * part / FM_DIVIDER as i64) * FM_GAIN) as i32
            });
            for &side in pair {
                let psg = if psg_on { i32::from(side) } else { 0 };
                self.mixed.push((psg + fm).clamp(i16::MIN.into(), i16::MAX.into()) as i16);
            }
        }
    }

    /// The last picture, as colours `0x0BGR` with four bits each.
    #[must_use]
    pub fn picture(&self) -> Picture<'_> {
        self.bus.vdp.picture()
    }

    /// The sound of the last frame: left and right in turn.
    #[must_use]
    pub fn sound(&self) -> &[i16] {
        &self.mixed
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
        io.section(*b"MSCO", 1, |io, _| {
            self.cpu.state(io);
            self.bus.state(io);
            self.start_held.state(io);
        });
    }
}
