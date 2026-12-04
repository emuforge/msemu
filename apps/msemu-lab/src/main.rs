//! The msemu compatibility lab: forge's lab of stepped consoles, with what it needs to know of the
//! Master System, Mark III and Game Gear. See `README.md`.
#![forbid(unsafe_code)]

mod watch;

use std::path::Path;
use std::process::ExitCode;

use forge_sweep::{Buttons, Lab, Machine, NotStarted, Picture};
use msemu_core::cartridge::BOARDS;
use msemu_core::input::button;
use msemu_core::{Console, Machine as Ms, Made, Mapper, Settings};
use serde_json::{Value, json};

use watch::{Core, Watched};

/// The ends of the names of games' files: the Master System's, and the Game Gear's.
const GAMES: &[&str] = &["sms", "gg"];

static LAB: Lab = Lab {
    emulator: "msemu",
    system: "sms",
    commit: env!("LAB_COMMIT"),
    games: include_str!("../games.tsv"),
    kinds: GAMES,
    identify,
    start,
};

use msemu::read;

fn identify(path: &Path) -> Result<String, String> {
    Ok(msemu_core::lab::identify(&read(path)?.0))
}

/// The console that the app chooses by itself: the one that the header is for, and a Game Gear
/// for a Game Gear game whose header does not say so.
fn turn_on(game: &[u8], gg: bool) -> Result<Ms, String> {
    let mut settings = Settings::default();
    let machine = Ms::load(game, &settings).map_err(|e| e.to_string())?;
    if !gg || machine.console().game_gear() {
        return Ok(machine);
    }
    let japan = machine.cartridge().made() == Some(Made::GgJapan);
    settings.console = Some(if japan { Console::GameGearJapan } else { Console::GameGear });
    Ms::load(game, &settings).map_err(|e| e.to_string())
}

fn start(path: &Path) -> Result<Box<dyn Machine>, NotStarted> {
    let (game, gg) = read(path).map_err(|_| NotStarted::File)?;
    let machine = turn_on(&game, gg).map_err(NotStarted::Game)?;
    let at_load = machine.cartridge().mapper();
    Ok(Box::new(Watched::new(Game { machine, at_load })))
}

struct Game {
    machine: Ms,
    /// The mapper when the game was loaded, before it wrote anything.
    at_load: Mapper,
}

/// Which buttons of the pad those are. Start is the Master System's pause button and the Game
/// Gear's Start, as on the app's gamepad. Button 1 goes on in most games, and 2 is the other one.
fn held(held: Buttons) -> u16 {
    let Buttons { start, yes, no, right, left, up, down } = held;
    [
        (start, button::START),
        (yes, button::ONE),
        (no, button::TWO),
        (right, button::RIGHT),
        (left, button::LEFT),
        (up, button::UP),
        (down, button::DOWN),
    ]
    .into_iter()
    .fold(0, |all, (on, bit)| if on { all | bit } else { all })
}

impl Machine for Game {
    fn rate(&self) -> f64 {
        self.machine.frame_rate()
    }

    fn run_frame(&mut self, buttons: Buttons) -> Result<(), String> {
        self.machine.run_frame([held(buttons), 0]);
        Ok(())
    }

    fn picture(&self) -> Picture {
        let picture = self.machine.picture();
        Picture {
            width: picture.width,
            height: picture.height,
            rgb: picture
                .pixels
                .iter()
                .take(picture.width * picture.height)
                .flat_map(|&colour| [0, 4, 8].map(|shift| (colour >> shift & 0x0F) as u8 * 0x11))
                .collect(),
        }
    }

    fn save_state(&mut self) -> Vec<u8> {
        self.machine.save_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        self.machine.load_state(state)
    }
}

impl Core for Game {
    fn sha1(&self) -> String {
        self.machine.cartridge().sha1().to_owned()
    }

    /// The console, the region code of the header, whether the core's table has the cartridge, the
    /// mapper when it was loaded (the table's, Codemasters' for their header, and otherwise Sega's
    /// until the first write to the ROM), and the mapper now.
    fn board(&self) -> Value {
        let cartridge = self.machine.cartridge();
        let in_table = BOARDS.iter().any(|(sha1, _)| *sha1 == cartridge.sha1());
        json!({
            "console": format!("{:?}", self.machine.console()),
            "header": cartridge.made().map(|made| format!("{made:?}")),
            "in_table": in_table,
            "mapper_at_load": format!("{:?}", self.at_load),
            "mapper": format!("{:?}", cartridge.mapper()),
        })
    }
}

/// Whether a board is worth a look: its mapper is not Sega's.
fn notable(board: &Value) -> bool {
    board["mapper"].as_str().is_some_and(|mapper| mapper != "Sega")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    watch::note_folder(&args);
    match args.first().map(String::as_str) {
        Some("steady") => watch::steady(&LAB, &args[1..]),
        Some("boards") => watch::boards(&LAB, &args[1..], notable),
        Some("help" | "--help" | "-h") | None => {
            let code = forge_sweep::main(&LAB);
            println!("{EXTRA}");
            code
        }
        _ => forge_sweep::main(&LAB),
    }
}

/// What this lab has besides forge's commands.
const EXTRA: &str = "  msemu-lab steady GAME... [--seconds N]
      whether each game runs the same twice from power on, and from a state
      saved halfway (20 s unless given)
  msemu-lab boards [--out DIR] [--all]
      what the runs found of their boards (core.json): the SHA-1, the run,
      its outcome, the console, the header's region code, whether the core's
      table has it, and the mapper when it was loaded and at the end; without
      --all, only runs whose mapper is not Sega's";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_games_is_as_it_should_be() {
        forge_sweep::games::check(LAB.games).unwrap();
    }

    #[test]
    fn each_button_is_its_own() {
        let press = |change: fn(&mut Buttons)| {
            let mut buttons = Buttons::default();
            change(&mut buttons);
            held(buttons)
        };
        let all = [
            press(|b| b.start = true),
            press(|b| b.yes = true),
            press(|b| b.no = true),
            press(|b| b.right = true),
            press(|b| b.left = true),
            press(|b| b.up = true),
            press(|b| b.down = true),
        ];
        assert_eq!(all.map(u16::count_ones), [1; 7]);
        assert_eq!(all.into_iter().fold(0, |all, bit| all | bit).count_ones(), 7);
        assert_eq!(held(Buttons::default()), 0);
    }

    /// A folder of this test's own.
    fn folder(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("msemu-lab-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A game of our own, 32 KB: it counts in RAM, and writes the count to $8000, which makes a
    /// board that is not known a Codemasters one. `ld hl,$c000; loop: inc (hl); ld a,(hl);
    /// ld ($8000),a; jr loop`
    fn counts() -> Vec<u8> {
        let mut game = vec![0; 0x8000];
        game[..10].copy_from_slice(&[0x21, 0x00, 0xC0, 0x34, 0x7E, 0x32, 0x00, 0x80, 0x18, 0xF9]);
        game
    }

    #[test]
    fn a_game_is_known_by_its_data_and_a_gg_file_is_a_game_gears() {
        let folder = folder("known");
        let (sms, gg) = (folder.join("made.sms"), folder.join("made.gg"));
        std::fs::write(&sms, counts()).unwrap();
        std::fs::write(&gg, counts()).unwrap();
        assert_eq!(identify(&sms), Ok(forge_app::files::game_id(&counts())));
        assert_eq!(identify(&sms), identify(&gg));
        assert!(!read(&sms).unwrap().1 && read(&gg).unwrap().1);
        assert!(turn_on(&counts(), true).unwrap().console().game_gear());
        assert!(!turn_on(&counts(), false).unwrap().console().game_gear());
        assert!(start(&folder.join("none.sms")).is_err());
        std::fs::write(&sms, []).unwrap();
        assert!(matches!(start(&sms), Err(NotStarted::Game(_))));
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn a_game_runs_and_goes_on_the_same_from_its_state() {
        let folder = folder("runs");
        let game = folder.join("made.sms");
        std::fs::write(&game, counts()).unwrap();
        let mut console = start(&game).unwrap_or_else(|_| panic!("it does not start"));
        assert!((59.0..61.0).contains(&console.rate()));
        console.run_frame(Buttons { start: true, ..Buttons::default() }).unwrap();
        let picture = console.picture();
        assert_eq!(picture.rgb.len(), picture.width * picture.height * 3);
        let state = console.save_state();
        console.run_frame(Buttons::default()).unwrap();
        let after = console.save_state();
        assert!(after != state);
        console.load_state(&state).unwrap();
        assert!(console.save_state() == state);
        console.run_frame(Buttons::default()).unwrap();
        assert!(console.save_state() == after);
        assert!(console.load_state(&state[..4]).is_err());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_board_says_which_mapper_the_first_write_chose() {
        let machine = turn_on(&counts(), false).unwrap();
        let at_load = machine.cartridge().mapper();
        let mut game = Game { machine, at_load };
        assert!(!notable(&game.board()));
        game.run_frame(Buttons::default()).unwrap();
        let board = game.board();
        assert_eq!(
            (&board["mapper_at_load"], &board["mapper"]),
            (&json!("Sega"), &json!("Codemasters"))
        );
        assert_eq!(board["in_table"], false);
        assert!(notable(&board));
        assert_eq!(game.sha1(), forge_app::files::game_id(&counts()));
    }

    #[test]
    fn steady_finds_a_game_of_our_own_the_same_each_time() {
        let folder = folder("steady");
        let game = folder.join("made.sms");
        std::fs::write(&game, counts()).unwrap();
        let found =
            watch::steady(&LAB, &[game.display().to_string(), "--seconds".into(), "4".into()]);
        assert_eq!(found, ExitCode::SUCCESS);
        let _ = std::fs::remove_dir_all(folder);
    }
}
