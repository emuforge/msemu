//! msemu's standalone mode. The app is forge's: this says what the Master System and the Game Gear
//! are, and joins their core to it.
//!
//! It is a library so that Android, and a front end with several cores in it, can load it: the
//! desktop's `main` (`main.rs`) and Android's `android_main` both start forge-app with
//! [`EMULATOR`], and a front end takes the core as [`CORE`].
//!
//! **A game is opened by its path** (`Opens::Paths`), as its file's name is what says whether it is
//! a Game Gear game: many Game Gear cartridges' headers do not say so.
#![deny(unsafe_code)]

use std::path::Path;

use forge_app::files;
use forge_app::screen::Screen;
use forge_app::standalone::{
    Button, Console, Core, Emulator, Opens, PLAYERS, Setting, Start, Values,
};
use msemu_core::input::button as pad;
use msemu_core::{Console as Kind, Machine, Made, Settings, Video};

const fn button(name: &'static str, pad: &'static str) -> Button {
    Button { name, pad }
}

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

static SETTINGS: [Setting; 2] = [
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
    },
    Setting {
        name: "region",
        label: "Video",
        values: Values::Choice(&["NTSC", "PAL"]),
        default: 0,
        at_reset: true,
        on_controls: false,
        excludes: "",
    },
];

/// What forge-app runs.
pub static EMULATOR: Emulator = Emulator {
    name: "msemu",
    version: env!("CARGO_PKG_VERSION"),
    commit: option_env!("EMUFORGE_BUILD_COMMIT"),
    files: &["sms", "gg", "zip"],
    buttons: &BUTTONS,
    settings: &SETTINGS,
    help: "\
Keys: arrows or W A S D, Z (1), X (2), Enter (pause or start), Backspace (reset)
Gamepad: D-pad or left stick, bottom button (1), right (2), start (pause or start), select (reset)",
    load: |_, _| Err("msemu opens games by their path".into()),
};

fn held_buttons(held: u16) -> u16 {
    BITS.iter()
        .enumerate()
        .fold(0, |all, (at, bit)| if held & 1 << at != 0 { all | bit } else { all })
}

/// A game's data, and whether its file says it is a Game Gear game: a `.gg` file, or a `.zip` with
/// one in it.
fn read(path: &Path) -> Result<(Vec<u8>, bool), String> {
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

struct Game {
    machine: Machine,
    /// The game's file, which its id is made from.
    data: Vec<u8>,
}

impl Game {
    fn open(path: &Path, start: &Start) -> Result<Box<dyn Console>, String> {
        let (data, gg) = read(path)?;
        let console = match usize::try_from(start[0]).unwrap_or(0) {
            0 => None,
            choice => CONSOLES.get(choice - 1).copied(),
        };
        let video = if start[1] == 1 { Video::Pal } else { Video::Ntsc };
        let mut settings = Settings { console, video, ..Settings::default() };
        let mut machine = Machine::load(&data, &settings).map_err(|e| e.to_string())?;
        // A Game Gear game whose header does not say so.
        if console.is_none() && gg && !machine.console().game_gear() {
            let japan = machine.cartridge().made() == Some(Made::GgJapan);
            settings.console = Some(if japan { Kind::GameGearJapan } else { Kind::GameGear });
            machine = Machine::load(&data, &settings).map_err(|e| e.to_string())?;
        }
        Ok(Box::new(Self { machine, data }))
    }
}

impl Console for Game {
    fn data(&self) -> Vec<u8> {
        self.data.clone()
    }

    fn about(&self) -> (&'static str, String) {
        ("Console", format!("{:?}", self.machine.console()))
    }

    fn run_frame(&mut self, held: [u16; PLAYERS]) {
        self.machine.run_frame([held_buttons(held[0]), held_buttons(held[1])]);
    }

    fn present(&mut self, screen: &mut Screen<'_>) -> Result<(), String> {
        let picture = self.machine.picture();
        // Each dot is written once, where the screen wants it: four bits a colour, twice.
        let into = screen.pixels(picture.width as u32, picture.height as u32);
        for (&colour, out) in picture.pixels.iter().zip(into.as_chunks_mut().0) {
            let [r, g, b] = [0, 4, 8].map(|shift| (colour >> shift & 0x0F) as u8 * 0x11);
            *out = [r, g, b, 0xFF];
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

    fn set(&mut self, _setting: usize, _value: i32) {}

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

/// The core as a front end takes it: a game is opened by its path.
pub static CORE: Core = Core { emulator: &EMULATOR, opens: Opens::Paths(Game::open) };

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
    forge_app::standalone::main_with_paths(&EMULATOR, Game::open)
}

/// Where Android starts the app (forge-app's NativeActivity). A front end with several cores in
/// one library has its own, and turns this one off (the `activity` feature).
#[cfg(all(target_os = "android", feature = "activity"))]
#[allow(unsafe_code, reason = "the activity finds the app by this name")]
#[unsafe(no_mangle)]
fn android_main(app: forge_app::standalone::AndroidApp) {
    forge_app::standalone::android_main_with_paths(&EMULATOR, Game::open, app);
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
        let Values::Choice(names) = SETTINGS[0].values else { panic!("a choice") };
        assert_eq!(names.len(), CONSOLES.len() + 1);
    }
}
