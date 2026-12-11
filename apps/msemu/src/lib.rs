//! msemu's standalone mode. The app is forge's: this says what the Master System and the Game Gear
//! are, and joins their core to it.
//!
//! It is a library so that Android, and a front end with several cores in it, can load it: the
//! desktop's `main` (`main.rs`) and Android's `android_main` both start forge-app with
//! [`EMULATOR`], and a front end takes the core as [`CORE`].
//!
//! **A game is opened by its path** (`Opens::Paths`), as its file's name is what says whether it is
//! a Game Gear game: many Game Gear cartridges' headers do not say so.
//!
//! **The controller ports** each have a setting for what is plugged in (`docs/hw/controllers.md`).
//! The mouse is the first port's Light Phaser or paddle that there is: it aims the phaser, whose
//! trigger is its left button (the right one shoots away from the screen), and turns the paddle
//! across the picture, whose button is the left one. A paddle follows its player's right stick
//! instead while that is pushed. Each player's button 1 is the trigger and the paddle's button
//! too.
#![deny(unsafe_code)]

use std::path::Path;

use forge_app::files;
use forge_app::screen::Screen;
use forge_app::standalone::{
    Axis, Button, Console, Core, Emulator, Input, Opens, PLAYERS, Pointer, Setting, Start, Values,
};
#[cfg(feature = "lcd")]
use forge_extra_lcd::{BlendMode, ColorProfile, FrameBlender, LcdColorCorrector};
#[cfg(feature = "ntsc")]
use forge_extra_ntsc::{NtscFilter, NtscMode};
#[cfg(feature = "overscan")]
use forge_extra_overscan::OverscanPreset;
use msemu_core::input::button as pad;
use msemu_core::{Console as Kind, Device, Eye, Machine, Mapper, Settings, Video};

const fn button(name: &'static str, pad: &'static str) -> Button {
    Button { name, pad }
}

/// Each colour of the core's pictures (`0x0BGR`, four bits each) as the screen takes it: each four
/// bits twice, then an opaque alpha.
static RGBA: [[u8; 4]; 4096] = {
    let mut table = [[0; 4]; 4096];
    let mut colour = 0;
    while colour < 4096 {
        let [r, g, b] = [colour & 0x0F, (colour >> 4) & 0x0F, (colour >> 8) & 0x0F];
        table[colour] = [r as u8 * 0x11, g as u8 * 0x11, b as u8 * 0x11, 0xFF];
        colour += 1;
    }
    table
};

/// By position, as on the console's own controller: button 1 on the left, 2 on the right. The
/// pause button (the Game Gear's Start) is the gamepad's start, and the reset button its select.
static BUTTONS: [Button; 8] = [
    button("1", "south"),
    button("2", "east"),
    button("start", "start"),
    button("reset", "select"),
    button("up", "up"),
    button("down", "down"),
    button("left", "left"),
    button("right", "right"),
];

/// What each of them is for the core, in the same order.
const BITS: [u16; 8] =
    [pad::ONE, pad::TWO, pad::START, pad::RESET, pad::UP, pad::DOWN, pad::LEFT, pad::RIGHT];

/// The consoles of the first setting, after "Auto".
const CONSOLES: [Kind; 6] = [
    Kind::MasterSystem,
    Kind::MasterSystem2,
    Kind::MasterSystemJapan,
    Kind::MarkIii,
    Kind::GameGear,
    Kind::GameGearJapan,
];

/// What can be plugged into a port, in the order of [`Device::ALL`].
const DEVICES: Values =
    Values::Choice(&["Control Pad", "Light Phaser", "Paddle", "Paddle (export)"]);

const fn setting(
    name: &'static str,
    label: &'static str,
    values: Values,
    default: i32,
    at_reset: bool,
    on_controls: bool,
) -> Setting {
    Setting { name, label, values, default, at_reset, on_controls, excludes: "", per_game: false }
}

/// Flat settings list ordered from most-used player options to advanced hardware options.
static SETTINGS: &[Setting] = &[
    setting(
        "console",
        "Console",
        Values::Choice(&[
            "Auto",
            "Master System",
            "Master System II",
            "Master System (Japan)",
            "Mark III",
            "Game Gear",
            "Game Gear (Japan)",
        ]),
        0,
        true,
        false,
    ),
    setting("region", "Video", Values::Choice(&["NTSC", "PAL"]), 0, true, false),
    setting(
        "fm_sound",
        "FM sound (YM2413)",
        Values::Choice(&["Auto", "On", "Off"]),
        0,
        true,
        false,
    ),
    setting("port_a", "Port 1", DEVICES, 0, false, true),
    setting("port_b", "Port 2", DEVICES, 0, false, true),
    setting("phaser_crosshair", "Light Phaser crosshair", Values::Toggle, 0, false, true),
    #[cfg(feature = "overscan")]
    setting(
        "hide_left_bar",
        "Hide SMS left bar",
        Values::Choice(forge_extra_overscan::SMS_LEFT_BAR_CHOICES),
        0,
        false,
        false,
    ),
    #[cfg(feature = "overscan")]
    setting(
        "overscan",
        "Overscan",
        Values::Choice(forge_extra_overscan::STANDARD_CHOICES),
        0,
        false,
        false,
    ),
    #[cfg(feature = "gg_extended")]
    setting("gg_extended", "Extended screen (256x192)", Values::Toggle, 0, false, false),
    #[cfg(feature = "lcd")]
    setting(
        "color_correction",
        "LCD color correction",
        Values::Choice(forge_extra_lcd::GAME_GEAR_COLOR_CHOICES),
        0,
        false,
        false,
    ),
    #[cfg(feature = "lcd")]
    setting(
        "frame_blending",
        "LCD frame blending",
        Values::Choice(forge_extra_lcd::BLEND_CHOICES),
        0,
        false,
        false,
    ),
    #[cfg(feature = "ntsc")]
    setting(
        "ntsc_filter",
        "NTSC filter",
        Values::Choice(forge_extra_ntsc::BLEED_CHOICES),
        0,
        false,
        false,
    ),
    #[cfg(feature = "no_sprite_limit")]
    setting("no_sprite_limit", "Remove sprite limit", Values::Toggle, 0, false, false),
    #[cfg(feature = "glasses_3d")]
    setting(
        "glasses_3d",
        "3-D glasses mode",
        Values::Choice(&["Off", "Side-by-Side", "Anaglyph (Red/Cyan)"]),
        0,
        false,
        false,
    ),
    // A game for the 3-D glasses shows each eye's picture in turn, and without the glasses both
    // are seen at once, doubled and flickering. This shows one eye's pictures steadily at half rate.
    setting(
        "one_eye",
        "3-D glasses: one eye",
        Values::Choice(&["Off", "Left", "Right"]),
        0,
        false,
        false,
    ),
    #[cfg(feature = "audio_mix")]
    setting("fm_volume", "FM volume", Values::Range(0, 200, 10, "%"), 100, false, false),
    #[cfg(feature = "audio_mix")]
    setting("psg_volume", "PSG volume", Values::Range(0, 200, 10, "%"), 100, false, false),
    setting(
        "mapper",
        "Mapper",
        Values::Choice(&["Auto", "Sega", "Codemasters", "Korean", "MSX"]),
        0,
        true,
        false,
    ),
];

/// Looks up the index of a setting in [`SETTINGS`] by its key name.
fn setting_index(name: &str) -> Option<usize> {
    SETTINGS.iter().position(|s| s.name == name)
}

/// Reads a setting's current integer value from `settings`, falling back to its default.
fn setting_value(settings: &[i32], name: &str) -> i32 {
    setting_index(name)
        .map(|i| settings.get(i).copied().unwrap_or(SETTINGS[i].default))
        .unwrap_or(0)
}

/// The paddle's axis: the right stick across, clockwise to the right.
static AXES: [Axis; 1] =
    [Axis { names: ["paddle_left", "paddle_right"], pad: "right_x", keys: i16::MAX }];

/// Frames that the menu's reset holds the Master System's reset button: 6, a tenth of a second.
/// It is only a bit that games read ($DD bit 4, "Peripheral Ports"), mostly once a frame, and some
/// act when it is let go; a tenth of a second is about the shortest press of a person's finger
/// (guess), so every game that reads it once a frame sees it pressed and then let go.
const RESET_FRAMES: u8 = 6;

/// Stereoscopic 3-D glasses compositing mode.
#[cfg(feature = "glasses_3d")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Glasses3dMode {
    #[default]
    Off,
    SideBySide,
    Anaglyph,
}

#[cfg(feature = "glasses_3d")]
impl Glasses3dMode {
    const fn from_index(index: usize) -> Self {
        match index {
            1 => Self::SideBySide,
            2 => Self::Anaglyph,
            _ => Self::Off,
        }
    }

    const fn is_off(self) -> bool {
        matches!(self, Self::Off)
    }
}

/// What forge-app runs.
pub static EMULATOR: Emulator = Emulator {
    name: "msemu",
    version: env!("CARGO_PKG_VERSION"),
    commit: option_env!("EMUFORGE_BUILD_COMMIT"),
    files: &["gg", "sms"],
    buttons: &BUTTONS,
    own_screen: false,
    settings: SETTINGS,
    help: "\
Keys: arrows or W A S D, Z (1), X (2), Enter (pause or start), Backspace (reset)
Gamepad: D-pad or left stick, bottom button (1), right (2), start (pause or start), select (reset)
Port 1 and Port 2 in the controls say what is plugged in:
  Light Phaser        the mouse aims, its left button pulls the trigger, and the right one shoots
                      away from the screen; button 1 pulls the trigger too
  Paddle              the mouse across the picture, or the right stick; the left button or
                      button 1 is its button. \"Paddle\" is the one sold in Japan, for a Japanese
                      console; \"Paddle (export)\" is the one that games look for elsewhere
  The mouse is the first port's that has one of these. The Game Gear has no ports.",
    load: Game::load,
};

fn held_buttons(held: u16) -> u16 {
    BITS.iter()
        .enumerate()
        .fold(0, |all, (at, bit)| if held & 1 << at != 0 { all | bit } else { all })
}

/// A game's data, and whether its file says it is a Game Gear game: a `.gg` file, or a `.zip` with
/// one in it. The lab and `msemu-dev` read games with it too.
///
/// # Errors
/// The file cannot be read, or has no game in it.
pub fn read(path: &Path) -> Result<(Vec<u8>, bool), String> {
    let zip = path.extension().is_some_and(|end| end.eq_ignore_ascii_case("zip"));
    if zip {
        if let Ok(data) = files::read_game(path, &["gg"]) {
            return Ok((data, true));
        }
        return files::read_game(path, &["sms"]).map(|data| (data, false));
    }
    let gg = path.extension().is_some_and(|end| end.eq_ignore_ascii_case("gg"));
    files::read_game(path, &["sms", "gg"]).map(|data| (data, gg))
}

/// Where a paddle's knob is for a stick's axis: all the way left is 0, the middle 128.
fn knob_of_axis(axis: i16) -> u8 {
    ((i32::from(axis) + 32767) * 255 / 65534) as u8
}

/// Where a paddle's knob is for a dot across a picture this wide: its whole width is the whole way.
fn knob_of_dot(x: i32, width: usize) -> u8 {
    let last = width.max(2) as i32 - 1;
    (x.clamp(0, last) * 255 / last) as u8
}

/// Draws a high-contrast 9x9 Light Phaser aim crosshair onto an RGBA8 framebuffer.
fn draw_crosshair(rgba: &mut [u8], width: usize, height: usize, cx: i32, cy: i32) {
    let set_px = |buf: &mut [u8], x: i32, y: i32, color: [u8; 4]| {
        if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
            let idx = ((y as usize) * width + (x as usize)) * 4;
            buf[idx..idx + 4].copy_from_slice(&color);
        }
    };
    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];
    for d in -4..=4 {
        set_px(rgba, cx + d, cy - 1, BLACK);
        set_px(rgba, cx + d, cy + 1, BLACK);
        set_px(rgba, cx - 1, cy + d, BLACK);
        set_px(rgba, cx + 1, cy + d, BLACK);
    }
    for d in -4..=4 {
        set_px(rgba, cx + d, cy, WHITE);
        set_px(rgba, cx, cy + d, WHITE);
    }
}

struct Game {
    machine: Machine,
    /// The game's file, which its id is made from.
    data: Vec<u8>,
    /// What the mouse does in the frames that are run next.
    pointer: Pointer,
    /// Whether to draw an aiming crosshair when a Light Phaser is connected.
    phaser_crosshair: bool,
    /// Which eye's pictures are shown, or both.
    one_eye: Option<Eye>,
    /// Frames that the reset button is still held.
    reset_held: u8,
    /// Scratch RGBA buffer allocated only when video post-processing is active.
    video_buf: Vec<u8>,
    #[cfg(feature = "overscan")]
    hide_left_bar: OverscanPreset,
    #[cfg(feature = "overscan")]
    overscan: OverscanPreset,
    #[cfg(feature = "overscan")]
    crop_buf: Vec<u8>,
    #[cfg(feature = "gg_extended")]
    gg_extended: bool,
    #[cfg(feature = "glasses_3d")]
    glasses_3d: Glasses3dMode,
    #[cfg(feature = "glasses_3d")]
    eye_left_buf: Vec<u8>,
    #[cfg(feature = "glasses_3d")]
    eye_right_buf: Vec<u8>,
    #[cfg(feature = "glasses_3d")]
    eye_dims: (usize, usize),
    #[cfg(feature = "glasses_3d")]
    sbs_buf: Vec<u8>,
    #[cfg(feature = "lcd")]
    lcd_color: LcdColorCorrector,
    #[cfg(feature = "lcd")]
    lcd_blend_mode: BlendMode,
    #[cfg(feature = "lcd")]
    lcd_blender: FrameBlender,
    #[cfg(feature = "ntsc")]
    ntsc_mode: NtscMode,
    #[cfg(feature = "ntsc")]
    ntsc_filter: NtscFilter,
    #[cfg(feature = "audio_mix")]
    fm_volume: u16,
    #[cfg(feature = "audio_mix")]
    psg_volume: u16,
}

impl Game {
    fn new(machine: Machine, data: Vec<u8>, start: &[i32]) -> Self {
        let mut game = Self {
            machine,
            data,
            pointer: Pointer::default(),
            phaser_crosshair: false,
            one_eye: None,
            reset_held: 0,
            video_buf: Vec::new(),
            #[cfg(feature = "overscan")]
            hide_left_bar: OverscanPreset::Off,
            #[cfg(feature = "overscan")]
            overscan: OverscanPreset::Off,
            #[cfg(feature = "overscan")]
            crop_buf: Vec::new(),
            #[cfg(feature = "gg_extended")]
            gg_extended: false,
            #[cfg(feature = "glasses_3d")]
            glasses_3d: Glasses3dMode::Off,
            #[cfg(feature = "glasses_3d")]
            eye_left_buf: Vec::new(),
            #[cfg(feature = "glasses_3d")]
            eye_right_buf: Vec::new(),
            #[cfg(feature = "glasses_3d")]
            eye_dims: (0, 0),
            #[cfg(feature = "glasses_3d")]
            sbs_buf: Vec::new(),
            #[cfg(feature = "lcd")]
            lcd_color: LcdColorCorrector::new(),
            #[cfg(feature = "lcd")]
            lcd_blend_mode: BlendMode::Off,
            #[cfg(feature = "lcd")]
            lcd_blender: FrameBlender::new(),
            #[cfg(feature = "ntsc")]
            ntsc_mode: NtscMode::Off,
            #[cfg(feature = "ntsc")]
            ntsc_filter: NtscFilter::new(),
            #[cfg(feature = "audio_mix")]
            fm_volume: 100,
            #[cfg(feature = "audio_mix")]
            psg_volume: 100,
        };
        for (idx, s) in SETTINGS.iter().enumerate() {
            if !s.at_reset {
                let value = start.get(idx).copied().unwrap_or(s.default);
                game.set(idx, value);
            }
        }
        game
    }

    fn is_game_gear(&self) -> bool {
        self.machine.console().game_gear()
    }

    /// The port that the mouse is for: the first with a Light Phaser or a paddle.
    fn mouse_port(&self) -> Option<usize> {
        if self.is_game_gear() {
            return None;
        }
        (0..2).find(|&port| self.machine.plugged(port).points())
    }

    /// Active crosshair coordinates when a Light Phaser is connected and crosshair display is on.
    fn active_crosshair(&self) -> Option<(i32, i32)> {
        if !self.phaser_crosshair {
            return None;
        }
        let port = self.mouse_port()?;
        if self.machine.plugged(port) != Device::Phaser {
            return None;
        }
        self.pointer.dot
    }

    /// What the mouse and the sticks do to the devices, and the buttons that they press.
    fn devices(&mut self, input: &[Input; PLAYERS], held: &mut [u16; 2]) {
        let mouse = self.mouse_port();
        let width = self.machine.picture().width;
        for (port, held) in held.iter_mut().enumerate() {
            let Pointer { dot, buttons: [left, right] } =
                if mouse == Some(port) { self.pointer } else { Pointer::default() };
            match self.machine.plugged(port) {
                Device::Pad => {}
                Device::Phaser => {
                    self.machine.aim(port, dot.filter(|_| !right));
                    if left || right {
                        *held |= pad::ONE;
                    }
                }
                Device::Paddle | Device::ExportPaddle => {
                    let axis = input[port].axes[0];
                    let knob = if axis != 0 {
                        knob_of_axis(axis)
                    } else {
                        dot.map_or(128, |(x, _)| knob_of_dot(x, width))
                    };
                    self.machine.turn(port, knob);
                    if left {
                        *held |= pad::ONE;
                    }
                }
            }
        }
    }

    fn load(data: &[u8], start: &Start) -> Result<Box<dyn Console>, String> {
        let gg = start.game_name().is_some_and(|name| {
            Path::new(name).extension().is_some_and(|end| end.eq_ignore_ascii_case("gg"))
        });
        let settings_slice = start.settings();
        let console = match usize::try_from(setting_value(settings_slice, "console")).unwrap_or(0) {
            0 => None,
            choice => CONSOLES.get(choice - 1).copied(),
        };
        let video =
            if setting_value(settings_slice, "region") == 1 { Video::Pal } else { Video::Ntsc };
        let fm_sound = match setting_value(settings_slice, "fm_sound") {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
        let mapper = match setting_value(settings_slice, "mapper") {
            1 => Some(Mapper::Sega),
            2 => Some(Mapper::Codemasters),
            3 => Some(Mapper::Korean),
            4 => Some(Mapper::Msx),
            _ => None,
        };
        let settings = Settings {
            console,
            video,
            game_gear_file: Some(gg),
            fm_sound,
            mapper,
            ..Settings::default()
        };
        let machine = Machine::load(data, &settings).map_err(|e| e.to_string())?;
        Ok(Box::new(Self::new(machine, data.to_vec(), settings_slice)))
    }

    fn current_picture(&self) -> msemu_core::Picture<'_> {
        #[cfg(feature = "gg_extended")]
        if self.gg_extended && self.is_game_gear() {
            return self.machine.extended_picture();
        }
        self.machine.picture()
    }

    fn video_postprocess_active(&self) -> bool {
        if self.active_crosshair().is_some() {
            return true;
        }
        #[cfg(feature = "overscan")]
        if !self.is_game_gear() && (!self.hide_left_bar.is_off() || !self.overscan.is_off()) {
            return true;
        }
        #[cfg(feature = "glasses_3d")]
        if !self.is_game_gear() && !self.glasses_3d.is_off() && self.machine.eye().is_some() {
            return true;
        }
        #[cfg(feature = "lcd")]
        if self.is_game_gear() && (!self.lcd_color.is_off() || !self.lcd_blend_mode.is_off()) {
            return true;
        }
        #[cfg(feature = "ntsc")]
        if !self.ntsc_mode.is_off() {
            return true;
        }
        false
    }
}

impl Console for Game {
    fn data(&self) -> Vec<u8> {
        self.data.clone()
    }

    fn about(&self) -> (&'static str, String) {
        ("Console", format!("{:?}", self.machine.console()))
    }

    fn step(&mut self, input: &[Input; PLAYERS]) -> Result<(), String> {
        let mut held = [0, 1].map(|player| held_buttons(input[player].buttons as u16));
        self.devices(input, &mut held);
        if self.reset_held > 0 {
            self.reset_held -= 1;
            held[0] |= pad::RESET;
        }
        self.machine.run_frame(held);
        Ok(())
    }

    fn uses_mouse(&self) -> bool {
        self.mouse_port().is_some()
    }

    fn set_pointer(&mut self, pointer: Pointer) {
        self.pointer = pointer;
    }

    fn axes(&self) -> &'static [Axis] {
        &AXES
    }

    /// The Master System's reset button, on the consoles that have one: it is held for
    /// [`RESET_FRAMES`].
    fn reset(&mut self) -> bool {
        let has = self.machine.console().reset_button();
        if has {
            self.reset_held = RESET_FRAMES;
        }
        has
    }

    fn present(&mut self, screen: &mut Screen<'_>) -> Result<(), String> {
        // One-eye 3-D mode: skip the unselected eye's frame when stereoscopic mode is Off.
        let suppress_one_eye = {
            #[cfg(feature = "glasses_3d")]
            {
                self.glasses_3d.is_off()
            }
            #[cfg(not(feature = "glasses_3d"))]
            {
                true
            }
        };
        if suppress_one_eye
            && let (Some(shown), Some(eye)) = (self.one_eye, self.machine.eye())
            && shown != eye
        {
            return Ok(());
        }

        if !self.video_postprocess_active() {
            let picture = self.current_picture();
            let into = screen.pixels(picture.width as u32, picture.height as u32);
            for (&colour, out) in picture.pixels.iter().zip(into.as_chunks_mut::<4>().0) {
                *out = RGBA[usize::from(colour & 0x0FFF)];
            }
            return Ok(());
        }

        let (w, h) = {
            #[cfg(feature = "gg_extended")]
            let use_extended = self.gg_extended && self.is_game_gear();
            #[cfg(not(feature = "gg_extended"))]
            let use_extended = false;
            let picture =
                if use_extended { self.machine.extended_picture() } else { self.machine.picture() };
            let byte_len = picture.width * picture.height * 4;
            self.video_buf.resize(byte_len, 0);
            for (&colour, out) in picture.pixels.iter().zip(self.video_buf.as_chunks_mut::<4>().0) {
                *out = RGBA[usize::from(colour & 0x0FFF)];
            }
            (picture.width, picture.height)
        };

        #[cfg(feature = "overscan")]
        if !self.is_game_gear() && !self.hide_left_bar.is_off() {
            forge_extra_overscan::mask_rgba_in_place(
                &mut self.video_buf,
                w,
                h,
                self.hide_left_bar.crop(),
            );
        }

        #[cfg(feature = "lcd")]
        if self.is_game_gear() {
            if !self.lcd_color.is_off() {
                self.lcd_color.apply_rgba(&mut self.video_buf);
            }
            if !self.lcd_blend_mode.is_off() {
                self.lcd_blender.apply_rgba(&mut self.video_buf, self.lcd_blend_mode);
            }
        }

        #[cfg(feature = "ntsc")]
        if !self.ntsc_mode.is_off() {
            self.ntsc_filter.apply_rgba(&mut self.video_buf, w, h, self.ntsc_mode);
        }

        if let Some((cx, cy)) = self.active_crosshair() {
            draw_crosshair(&mut self.video_buf, w, h, cx, cy);
        }

        #[cfg(feature = "glasses_3d")]
        if !self.is_game_gear()
            && !self.glasses_3d.is_off()
            && let Some(eye) = self.machine.eye()
        {
            if self.eye_dims != (w, h) {
                self.eye_left_buf.clear();
                self.eye_right_buf.clear();
                self.eye_dims = (w, h);
            }
            match eye {
                Eye::Left => {
                    self.eye_left_buf.resize(self.video_buf.len(), 0);
                    self.eye_left_buf.copy_from_slice(&self.video_buf);
                }
                Eye::Right => {
                    self.eye_right_buf.resize(self.video_buf.len(), 0);
                    self.eye_right_buf.copy_from_slice(&self.video_buf);
                }
            }
            if self.eye_left_buf.len() == self.video_buf.len()
                && self.eye_right_buf.len() == self.video_buf.len()
            {
                match self.glasses_3d {
                    Glasses3dMode::Off => {}
                    Glasses3dMode::Anaglyph => {
                        for ((out, l), r) in self
                            .video_buf
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                            .zip(self.eye_left_buf.as_chunks::<4>().0)
                            .zip(self.eye_right_buf.as_chunks::<4>().0)
                        {
                            out[0] = l[0];
                            out[1] = r[1];
                            out[2] = r[2];
                            out[3] = 255;
                        }
                    }
                    Glasses3dMode::SideBySide => {
                        let out_w = w * 2;
                        self.sbs_buf.resize(out_w * h * 4, 0);
                        let row_bytes = w * 4;
                        let out_stride = out_w * 4;
                        for y in 0..h {
                            let src_off = y * row_bytes;
                            let dst_off = y * out_stride;
                            self.sbs_buf[dst_off..(dst_off + row_bytes)].copy_from_slice(
                                &self.eye_left_buf[src_off..(src_off + row_bytes)],
                            );
                            self.sbs_buf[(dst_off + row_bytes)..(dst_off + out_stride)]
                                .copy_from_slice(
                                    &self.eye_right_buf[src_off..(src_off + row_bytes)],
                                );
                        }
                        let into = screen.pixels(out_w as u32, h as u32);
                        into.copy_from_slice(&self.sbs_buf);
                        return Ok(());
                    }
                }
            }
        }

        #[cfg(feature = "overscan")]
        if !self.is_game_gear() && !self.overscan.is_off() {
            let crop = self.overscan.crop_for_dimensions(w, h);
            if !crop.is_empty() {
                let (cw, ch) = forge_extra_overscan::crop_rgba(
                    &self.video_buf,
                    w,
                    h,
                    crop,
                    &mut self.crop_buf,
                );
                let into = screen.pixels(cw as u32, ch as u32);
                into.copy_from_slice(&self.crop_buf);
                return Ok(());
            }
        }

        let into = screen.pixels(w as u32, h as u32);
        into.copy_from_slice(&self.video_buf);
        Ok(())
    }

    fn square(&self) -> f64 {
        let picture = self.current_picture();
        #[cfg(feature = "glasses_3d")]
        if !self.is_game_gear()
            && self.glasses_3d == Glasses3dMode::SideBySide
            && self.machine.eye().is_some()
        {
            return (picture.width * 2) as f64 / picture.height as f64;
        }
        #[cfg(feature = "overscan")]
        if !self.is_game_gear() && !self.overscan.is_off() {
            let crop = self.overscan.crop_for_dimensions(picture.width, picture.height);
            if !crop.is_empty() {
                let clamped = forge_extra_overscan::clamp_crop(picture.width, picture.height, crop);
                let cw = picture.width - clamped.left - clamped.right;
                let ch = picture.height - clamped.top - clamped.bottom;
                return cw as f64 / ch as f64;
            }
        }
        picture.width as f64 / picture.height as f64
    }

    fn preferred_shape(&self) -> Option<f64> {
        #[cfg(feature = "glasses_3d")]
        if !self.is_game_gear()
            && self.glasses_3d == Glasses3dMode::SideBySide
            && self.machine.eye().is_some()
        {
            return Some(8.0 / 3.0);
        }
        None
    }

    fn sound(&self) -> &[i16] {
        self.machine.sound()
    }

    fn sound_rate(&self) -> f64 {
        self.machine.sound_rate()
    }

    fn frame_rate(&self) -> f64 {
        self.machine.frame_rate()
    }

    fn set(&mut self, setting: usize, value: i32) {
        let Some(info) = SETTINGS.get(setting) else {
            return;
        };
        let device = || Device::ALL.get(usize::try_from(value).unwrap_or(0)).copied();
        match info.name {
            "port_a" => self.machine.plug(0, device().unwrap_or_default()),
            "port_b" => self.machine.plug(1, device().unwrap_or_default()),
            "phaser_crosshair" => self.phaser_crosshair = value != 0,
            "one_eye" => {
                self.one_eye = match value {
                    1 => Some(Eye::Left),
                    2 => Some(Eye::Right),
                    _ => None,
                };
            }
            #[cfg(feature = "overscan")]
            "hide_left_bar" => {
                self.hide_left_bar =
                    OverscanPreset::from_sms_left_bar_index(usize::try_from(value).unwrap_or(0));
            }
            #[cfg(feature = "overscan")]
            "overscan" => {
                self.overscan =
                    OverscanPreset::from_standard_index(usize::try_from(value).unwrap_or(0));
            }
            #[cfg(feature = "gg_extended")]
            "gg_extended" => {
                self.gg_extended = value != 0;
            }
            #[cfg(feature = "glasses_3d")]
            "glasses_3d" => {
                self.glasses_3d = Glasses3dMode::from_index(usize::try_from(value).unwrap_or(0));
                if self.glasses_3d.is_off() {
                    self.eye_left_buf.clear();
                    self.eye_right_buf.clear();
                    self.sbs_buf.clear();
                    self.eye_dims = (0, 0);
                }
            }
            #[cfg(feature = "lcd")]
            "color_correction" => {
                self.lcd_color.set_profile(ColorProfile::from_game_gear_index(
                    usize::try_from(value).unwrap_or(0),
                ));
            }
            #[cfg(feature = "lcd")]
            "frame_blending" => {
                self.lcd_blend_mode =
                    BlendMode::from_blend_index(usize::try_from(value).unwrap_or(0));
                if self.lcd_blend_mode.is_off() {
                    self.lcd_blender.reset();
                }
            }
            #[cfg(feature = "no_sprite_limit")]
            "no_sprite_limit" => {
                self.machine.set_no_sprite_limit(value != 0);
            }
            #[cfg(feature = "ntsc")]
            "ntsc_filter" => {
                self.ntsc_mode = NtscMode::from_bleed_index(usize::try_from(value).unwrap_or(0));
                if self.ntsc_mode.is_off() {
                    self.ntsc_filter.reset();
                }
            }
            #[cfg(feature = "audio_mix")]
            "fm_volume" => {
                self.fm_volume = value.clamp(0, 200) as u16;
                self.machine.set_audio_volumes(self.fm_volume, self.psg_volume);
            }
            #[cfg(feature = "audio_mix")]
            "psg_volume" => {
                self.psg_volume = value.clamp(0, 200) as u16;
                self.machine.set_audio_volumes(self.fm_volume, self.psg_volume);
            }
            _ => {}
        }
    }

    fn shows_setting(&self, setting: usize) -> bool {
        let Some(info) = SETTINGS.get(setting) else {
            return true;
        };
        let gg = self.is_game_gear();
        match info.name {
            "gg_extended" | "color_correction" | "frame_blending" => gg,
            "fm_sound" | "port_a" | "port_b" | "phaser_crosshair" | "hide_left_bar"
            | "overscan" | "glasses_3d" | "one_eye" | "fm_volume" => !gg,
            _ => true,
        }
    }

    fn save_state(&mut self) -> Vec<u8> {
        self.machine.save_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        let res = self.machine.load_state(state);
        if res.is_ok() {
            #[cfg(feature = "lcd")]
            self.lcd_blender.reset();
            #[cfg(feature = "glasses_3d")]
            {
                self.eye_left_buf.clear();
                self.eye_right_buf.clear();
                self.eye_dims = (0, 0);
            }
        }
        res
    }

    fn battery(&self) -> Option<&[u8]> {
        self.machine.battery()
    }

    fn load_battery(&mut self, kept: &[u8]) -> bool {
        self.machine.load_battery(kept)
    }

    fn system_ram(&mut self) -> Option<&mut [u8]> {
        Some(self.machine.ram_mut())
    }
}

/// The core as a front end takes it: a game is read whole, and its filename says whether it is `.gg`.
pub static CORE: Core = Core { emulator: &EMULATOR, opens: Opens::Files };

/// What the desktop knows the app by: its id, its icon and its desktop entry (forge-app's
/// `desktop`). A front end can show the icon too.
pub const DESKTOP: forge_app::desktop::App = forge_app::desktop::App {
    id: "msemu",
    icon: Some(include_bytes!("../../../packaging/linux/msemu.png")),
    entry: Some(include_str!("../../../packaging/linux/msemu.desktop")),
};

/// Does all that the desktop app does.
#[cfg(not(target_os = "android"))]
pub fn main() -> std::process::ExitCode {
    forge_app::desktop::set(DESKTOP);
    forge_app::standalone::main(&EMULATOR)
}

/// Where Android starts the app (forge-app's NativeActivity). A front end with several cores in
/// one library has its own, and turns this one off (the `activity` feature).
#[cfg(all(target_os = "android", feature = "activity"))]
#[allow(unsafe_code, reason = "the activity finds the app by this name")]
#[unsafe(no_mangle)]
fn android_main(app: forge_app::standalone::AndroidApp) {
    forge_app::standalone::android_main(&EMULATOR, app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_values() -> Vec<i32> {
        SETTINGS.iter().map(|s| s.default).collect()
    }

    #[test]
    fn each_button_is_its_own_on_the_controller() {
        let all = (0..BUTTONS.len()).fold(0, |all, at| {
            let bit = held_buttons(1 << at);
            assert!(bit.is_power_of_two() && all & bit == 0, "{}", BUTTONS[at].name);
            all | bit
        });
        assert_eq!((all, held_buttons(0xFFFF)), (pad::ALL, pad::ALL));
    }

    #[test]
    fn the_console_setting_names_each_console() {
        let Values::Choice(names) = SETTINGS[setting_index("console").unwrap()].values else {
            panic!("a choice")
        };
        assert_eq!(names.len(), CONSOLES.len() + 1);
    }

    #[test]
    fn each_port_s_setting_names_each_device() {
        for name in ["port_a", "port_b"] {
            let Values::Choice(names) = SETTINGS[setting_index(name).unwrap()].values else {
                panic!("a choice")
            };
            assert_eq!(names.len(), Device::ALL.len());
        }
    }

    fn game(console: Kind, start: &[i32]) -> Game {
        let settings = Settings { console: Some(console), ..Settings::default() };
        let machine = Machine::load(&[0; 0x8000], &settings).expect("it loads");
        Game::new(machine, Vec::new(), start)
    }

    #[test]
    fn the_reset_button_is_held_for_six_frames_where_the_console_has_one() {
        let mut game = game(Kind::MasterSystem, &[]);
        assert!(game.reset());
        let input = [Input::default(); PLAYERS];
        for _ in 0..RESET_FRAMES {
            assert!(game.reset_held > 0);
            game.step(&input).expect("it runs");
        }
        assert_eq!(game.reset_held, 0);
        for console in [Kind::MasterSystem2, Kind::GameGear, Kind::GameGearJapan] {
            assert!(!self::game(console, &[]).reset(), "{console:?}");
        }
    }

    #[test]
    fn the_mouse_is_the_first_port_s_that_points_and_the_game_gear_has_none() {
        let mut vals = default_values();
        vals[setting_index("port_b").unwrap()] = 1;
        let mut game = game(Kind::MasterSystem, &vals);
        assert_eq!((game.mouse_port(), game.uses_mouse()), (Some(1), true));
        game.set(setting_index("port_a").unwrap(), 2);
        assert_eq!(game.mouse_port(), Some(0));
        game.set(setting_index("port_a").unwrap(), 0);
        game.set(setting_index("port_b").unwrap(), 0);
        assert!(!game.uses_mouse());
        vals[setting_index("port_a").unwrap()] = 1;
        assert_eq!(self::game(Kind::GameGear, &vals).mouse_port(), None);
    }

    #[test]
    fn the_paddle_s_whole_way_is_the_stick_s_and_the_picture_s_width() {
        assert_eq!([-32767, 0, 32767].map(knob_of_axis), [0, 127, 255]);
        assert_eq!([-5, 0, 128, 255, 300].map(|x| knob_of_dot(x, 256)), [0, 0, 128, 255, 255]);
    }

    #[test]
    fn one_eye_is_off_by_default() {
        let idx = setting_index("one_eye").unwrap();
        let mut game = game(Kind::MasterSystem, &[]);
        assert_eq!(game.one_eye, None);
        game.set(idx, 2);
        assert_eq!(game.one_eye, Some(Eye::Right));
        assert_eq!(SETTINGS[idx].default, 0);
    }

    #[test]
    fn fm_sound_mapper_system_ram_and_gg_setting_visibility_work() {
        let mut vals = default_values();
        vals[setting_index("console").unwrap()] = 1; // Master System (export, no FM by default)
        vals[setting_index("fm_sound").unwrap()] = 1; // Force YM2413 On
        vals[setting_index("mapper").unwrap()] = 3; // Korean
        let sms = Machine::load(
            &[0; 0x8000],
            &Settings {
                console: Some(Kind::MasterSystem),
                fm_sound: Some(true),
                mapper: Some(Mapper::Korean),
                ..Settings::default()
            },
        )
        .unwrap();
        assert!(sms.has_fm());
        assert_eq!(sms.cartridge().mapper(), Mapper::Korean);

        let mut sms_game = Game::new(sms, Vec::new(), &vals);
        assert_eq!(sms_game.system_ram().unwrap().len(), 0x2000);
        assert!(sms_game.shows_setting(setting_index("fm_sound").unwrap()));
        #[cfg(feature = "lcd")]
        assert!(!sms_game.shows_setting(setting_index("color_correction").unwrap()));

        let gg_game = game(Kind::GameGear, &default_values());
        assert!(!gg_game.shows_setting(setting_index("fm_sound").unwrap()));
        #[cfg(feature = "lcd")]
        assert!(gg_game.shows_setting(setting_index("color_correction").unwrap()));
        #[cfg(feature = "gg_extended")]
        assert!(gg_game.shows_setting(setting_index("gg_extended").unwrap()));
    }
}
