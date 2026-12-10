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
use msemu_core::input::button as pad;
use msemu_core::{Console as Kind, Device, Eye, Machine, Settings, Video};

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

/// The settings, by their places.
const CONSOLE: usize = 0;
const REGION: usize = 1;
const PORT_A: usize = 2;
const PORT_B: usize = 3;
const ONE_EYE: usize = 4;

/// What can be plugged into a port, in the order of [`Device::ALL`].
const DEVICES: Values =
    Values::Choice(&["Control Pad", "Light Phaser", "Paddle", "Paddle (export)"]);

/// A port's setting. What is plugged in can change while the game runs, as on the console.
const fn port(name: &'static str, label: &'static str) -> Setting {
    Setting {
        name,
        label,
        values: DEVICES,
        default: 0,
        at_reset: false,
        on_controls: true,
        excludes: "",
        per_game: false,
    }
}

static SETTINGS: [Setting; 5] = [
    Setting {
        name: "console",
        label: "Console",
        values: Values::Choice(&[
            "Auto",
            "Master System",
            "Master System II",
            "Master System (Japan)",
            "Mark III",
            "Game Gear",
            "Game Gear (Japan)",
        ]),
        default: 0,
        // It is which console it is.
        at_reset: true,
        on_controls: false,
        excludes: "",
        per_game: false,
    },
    Setting {
        name: "region",
        label: "Video",
        values: Values::Choice(&["NTSC", "PAL"]),
        default: 0,
        at_reset: true,
        on_controls: false,
        excludes: "",
        per_game: false,
    },
    port("port_a", "Port 1"),
    port("port_b", "Port 2"),
    // A game for the 3-D glasses shows each eye's picture in turn, and without the glasses both
    // are seen at once, doubled and flickering. There are no glasses to drive, so this shows one
    // eye's pictures, a steady picture without depth at half the rate. Off by default, as a game
    // that is not for them can write there too.
    Setting {
        name: "one_eye",
        label: "3-D glasses: one eye",
        values: Values::Choice(&["Off", "Left", "Right"]),
        default: 0,
        at_reset: false,
        on_controls: false,
        excludes: "",
        per_game: false,
    },
];

/// The paddle's axis: the right stick across, clockwise to the right.
static AXES: [Axis; 1] =
    [Axis { names: ["paddle_left", "paddle_right"], pad: "right_x", keys: i16::MAX }];

/// Frames that the menu's reset holds the Master System's reset button: 6, a tenth of a second.
/// It is only a bit that games read ($DD bit 4, "Peripheral Ports"), mostly once a frame, and some
/// act when it is let go; a tenth of a second is about the shortest press of a person's finger
/// (guess), so every game that reads it once a frame sees it pressed and then let go.
const RESET_FRAMES: u8 = 6;

/// What forge-app runs.
pub static EMULATOR: Emulator = Emulator {
    name: "msemu",
    version: env!("CARGO_PKG_VERSION"),
    commit: option_env!("EMUFORGE_BUILD_COMMIT"),
    files: &["gg", "sms"],
    buttons: &BUTTONS,
    own_screen: false,
    settings: &SETTINGS,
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

struct Game {
    machine: Machine,
    /// The game's file, which its id is made from.
    data: Vec<u8>,
    /// What the mouse does in the frames that are run next.
    pointer: Pointer,
    /// Which eye's pictures are shown, or both.
    one_eye: Option<Eye>,
    /// Frames that the reset button is still held.
    reset_held: u8,
}

impl Game {
    fn new(machine: Machine, data: Vec<u8>, start: &[i32]) -> Self {
        let mut game =
            Self { machine, data, pointer: Pointer::default(), one_eye: None, reset_held: 0 };
        for setting in [PORT_A, PORT_B, ONE_EYE] {
            game.set(setting, start.get(setting).copied().unwrap_or(0));
        }
        game
    }

    /// The port that the mouse is for: the first with a Light Phaser or a paddle.
    fn mouse_port(&self) -> Option<usize> {
        if self.machine.console().game_gear() {
            return None;
        }
        (0..2).find(|&port| self.machine.plugged(port).points())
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
        let console = match usize::try_from(start[CONSOLE]).unwrap_or(0) {
            0 => None,
            choice => CONSOLES.get(choice - 1).copied(),
        };
        let video = if start[REGION] == 1 { Video::Pal } else { Video::Ntsc };
        let settings = Settings { console, video, game_gear_file: Some(gg), ..Settings::default() };
        let machine = Machine::load(data, &settings).map_err(|e| e.to_string())?;
        Ok(Box::new(Self::new(machine, data.to_vec(), start.settings())))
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
        // The other eye's picture: the one before stays.
        if let (Some(shown), Some(eye)) = (self.one_eye, self.machine.eye())
            && shown != eye
        {
            return Ok(());
        }
        let picture = self.machine.picture();
        // Each dot is written once, where the screen wants it, from a table of all 4,096 colours.
        let into = screen.pixels(picture.width as u32, picture.height as u32);
        for (&colour, out) in picture.pixels.iter().zip(into.as_chunks_mut().0) {
            *out = RGBA[usize::from(colour & 0x0FFF)];
        }
        Ok(())
    }

    fn square(&self) -> f64 {
        let picture = self.machine.picture();
        picture.width as f64 / picture.height as f64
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
        let device = || Device::ALL.get(usize::try_from(value).unwrap_or(0)).copied();
        match setting {
            PORT_A => self.machine.plug(0, device().unwrap_or_default()),
            PORT_B => self.machine.plug(1, device().unwrap_or_default()),
            ONE_EYE => {
                self.one_eye = match value {
                    1 => Some(Eye::Left),
                    2 => Some(Eye::Right),
                    _ => None,
                };
            }
            _ => {}
        }
    }

    fn save_state(&mut self) -> Vec<u8> {
        self.machine.save_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        self.machine.load_state(state)
    }

    fn battery(&self) -> Option<&[u8]> {
        self.machine.battery()
    }

    fn load_battery(&mut self, kept: &[u8]) -> bool {
        self.machine.load_battery(kept)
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
        let Values::Choice(names) = SETTINGS[CONSOLE].values else { panic!("a choice") };
        assert_eq!(names.len(), CONSOLES.len() + 1);
    }

    #[test]
    fn each_port_s_setting_names_each_device() {
        for setting in [PORT_A, PORT_B] {
            let Values::Choice(names) = SETTINGS[setting].values else { panic!("a choice") };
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
        let mut game = game(Kind::MasterSystem, &[0, 0, 0, 1, 0]);
        assert_eq!((game.mouse_port(), game.uses_mouse()), (Some(1), true));
        game.set(PORT_A, 2);
        assert_eq!(game.mouse_port(), Some(0));
        game.set(PORT_A, 0);
        game.set(PORT_B, 0);
        assert!(!game.uses_mouse());
        assert_eq!(self::game(Kind::GameGear, &[0, 0, 1, 1, 0]).mouse_port(), None);
    }

    #[test]
    fn the_paddle_s_whole_way_is_the_stick_s_and_the_picture_s_width() {
        assert_eq!([-32767, 0, 32767].map(knob_of_axis), [0, 127, 255]);
        assert_eq!([-5, 0, 128, 255, 300].map(|x| knob_of_dot(x, 256)), [0, 0, 128, 255, 255]);
    }

    #[test]
    fn one_eye_is_off_by_default() {
        let mut game = game(Kind::MasterSystem, &[]);
        assert_eq!(game.one_eye, None);
        game.set(ONE_EYE, 2);
        assert_eq!(game.one_eye, Some(Eye::Right));
        assert_eq!(SETTINGS[ONE_EYE].default, 0);
    }
}
