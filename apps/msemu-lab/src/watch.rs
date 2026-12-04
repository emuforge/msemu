//! What this lab adds to forge's, and that knows no console:
//!
//! - **`core.json`** beside each run's record: what the core found of the cartridge's board, and a
//!   hash of the console's whole state at every second of the run. `boards` reads them out.
//! - **`steady`**: whether a game runs the same each time, and the same from a state saved halfway.
//!
//! forge-sweep has no place for what a core found, so this finds the run's folder from the
//! `sweep-one` command that forge-sweep starts each run with.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;

use forge_sweep::{Buttons, Lab, Machine, Picture};
use serde_json::{Value, json};

/// The file that a run leaves beside its record.
pub const FILE: &str = "core.json";

/// A console's core, as forge-sweep runs it, and what it found of the board.
pub trait Core: Machine {
    /// The SHA-1 of the cartridge's data, which the board tables are keyed by.
    fn sha1(&self) -> String;

    /// What it found of the cartridge's board, as it is now.
    fn board(&self) -> Value;
}

/// The run's folder, when this process is one run of a sweep.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Notes the run's folder, when the program was started as one run of a sweep (`sweep-one GAME
/// --out FOLDER`, as forge-sweep starts it).
pub fn note_folder(args: &[String]) {
    if args.first().is_some_and(|command| command == "sweep-one")
        && let Some(at) = args.iter().position(|arg| arg == "--out")
        && let Some(folder) = args.get(at + 1)
    {
        let _ = FOLDER.set(PathBuf::from(folder));
    }
}

/// FNV-1a, 64 bits.
#[must_use]
pub fn hash(data: &[u8]) -> u64 {
    data.iter()
        .fold(0xCBF2_9CE4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3))
}

/// A core that keeps a hash of its state every second, and writes `core.json` when the run ends.
///
/// Its states start with the number of frames run, so that the hashes are of the run that goes on:
/// forge-sweep measures the controls by going on from a state with other buttons and then loading
/// that state again, so the last time that a frame is reached is the run's own.
pub struct Watched<C: Core> {
    core: C,
    frame: u64,
    /// Frames in a second, rounded.
    every: u64,
    /// The hash of the state after each whole second, by frame.
    states: BTreeMap<u64, u64>,
    board_at_start: Value,
    folder: Option<PathBuf>,
}

impl<C: Core> Watched<C> {
    /// Watches a core that was just turned on. It writes `core.json` only in a run of a sweep.
    pub fn new(core: C) -> Self {
        let every = (core.rate().round() as u64).max(1);
        let board_at_start = core.board();
        Self {
            core,
            frame: 0,
            every,
            states: BTreeMap::new(),
            board_at_start,
            folder: FOLDER.get().cloned(),
        }
    }

    /// What `core.json` holds.
    fn found(&self) -> Value {
        let states: Vec<String> = self.states.values().map(|h| format!("{h:016x}")).collect();
        json!({
            "sha1": self.core.sha1(),
            "frames": self.frame,
            "every": self.every,
            "states": states,
            "board_at_start": self.board_at_start,
            "board": self.core.board(),
        })
    }
}

impl<C: Core> Machine for Watched<C> {
    fn rate(&self) -> f64 {
        self.core.rate()
    }

    fn run_frame(&mut self, held: Buttons) -> Result<(), String> {
        let ran = self.core.run_frame(held);
        self.frame += 1;
        if self.frame.is_multiple_of(self.every) {
            let state = self.core.save_state();
            self.states.insert(self.frame, hash(&state));
        }
        ran
    }

    fn picture(&self) -> Picture {
        self.core.picture()
    }

    fn save_state(&mut self) -> Vec<u8> {
        [&self.frame.to_le_bytes()[..], &self.core.save_state()].concat()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<(), String> {
        let (frame, rest) = state.split_first_chunk::<8>().ok_or("the state is too short")?;
        self.core.load_state(rest)?;
        self.frame = u64::from_le_bytes(*frame);
        Ok(())
    }
}

impl<C: Core> Drop for Watched<C> {
    fn drop(&mut self) {
        if let Some(folder) = &self.folder
            && let Ok(text) = serde_json::to_string_pretty(&self.found())
        {
            // A run whose note cannot be written still has its record.
            let _ = std::fs::write(folder.join(FILE), text);
        }
    }
}

/// The value of `--name` in `args`, and the arguments that are not options.
fn options(
    args: &[String],
    known: &[&str],
) -> Result<(BTreeMap<String, String>, Vec<String>), String> {
    let (mut options, mut plain) = (BTreeMap::new(), Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.strip_prefix("--") {
            None => plain.push(arg.clone()),
            Some(name) if known.contains(&name) => {
                let value = args.next().ok_or_else(|| format!("--{name} needs a value"))?;
                options.insert(name.to_owned(), value.clone());
            }
            Some(name) => return Err(format!("unknown option --{name}")),
        }
    }
    Ok((options, plain))
}

/// What `steady` holds in each frame: nothing for four seconds, then Start and the first button in
/// turn, and in the second half right, with the other buttons now and then. Every button is pressed
/// at some time.
fn script(frame: u64, frames: u64) -> Buttons {
    let Some(time) = frame.checked_sub(241) else { return Buttons::default() };
    let (turn, at) = (time / 100, time % 100);
    let second_half = frame > frames / 2;
    Buttons {
        start: !second_half && at < 10 && turn.is_multiple_of(2),
        yes: at < 10 && (second_half || turn % 2 == 1),
        no: second_half && (50..60).contains(&at),
        right: second_half && turn % 4 != 3,
        left: second_half && turn % 4 == 3 && at >= 20,
        up: (30..40).contains(&at),
        down: (70..80).contains(&at),
    }
}

/// Runs a game from power on for `frames`, with [`script`], and gives the hash of its state at
/// every whole second, and its state after `keep` frames.
fn run(
    machine: &mut dyn Machine,
    from: u64,
    frames: u64,
    every: u64,
    keep: u64,
) -> Result<(Vec<u64>, Vec<u8>), String> {
    let (mut states, mut kept) = (Vec::new(), Vec::new());
    for frame in from + 1..=frames {
        machine.run_frame(script(frame, frames))?;
        if frame.is_multiple_of(every) {
            states.push(hash(&machine.save_state()));
        }
        if frame == keep {
            kept = machine.save_state();
        }
    }
    Ok((states, kept))
}

/// What `steady` found of one game, or why it could not be checked.
fn steady_one(lab: &Lab, game: &Path, seconds: u64) -> Result<String, String> {
    let start = || (lab.start)(game).map_err(|why| format!("it does not start: {why:?}"));
    let mut first = start()?;
    let every = (first.rate().round() as u64).max(1);
    let (frames, half) = (seconds * every, seconds / 2 * every);
    let (states, saved) = run(&mut *first, 0, frames, every, half)?;
    let mut wrong = Vec::new();
    let differs = |a: &[u64], b: &[u64], from: u64| {
        a.iter().zip(b).position(|(a, b)| a != b).map(|at| at as u64 + from + 1)
    };
    // Again from power on, with the same buttons
    let (again, _) = run(&mut *start()?, 0, frames, every, 0)?;
    if let Some(second) = differs(&states, &again, 0) {
        wrong.push(format!("a second run differs from second {second}"));
    }
    // A state saved halfway, loaded into a console that was just turned on
    let mut loaded = start()?;
    loaded.load_state(&saved).map_err(|why| format!("its own state cannot be loaded: {why}"))?;
    if loaded.save_state() != saved {
        wrong.push("a state that was loaded is not saved as it was".into());
    }
    let (after, _) = run(&mut *loaded, half, frames, every, 0)?;
    let skip = usize::try_from(seconds / 2).unwrap_or(usize::MAX);
    if let Some(second) = differs(&states[skip.min(states.len())..], &after, seconds / 2) {
        wrong.push(format!(
            "from the state saved at second {}, second {second} differs",
            seconds / 2
        ));
    }
    let last = states.last().map_or_else(String::new, |h| format!("{h:016x}"));
    Ok(if wrong.is_empty() {
        format!("the same each time and from its state, {seconds} s, last state {last}")
    } else {
        wrong.join("; ")
    })
}

/// `steady GAME... [--seconds N]`.
pub fn steady(lab: &Lab, args: &[String]) -> ExitCode {
    let checked = options(args, &["seconds"]).and_then(|(options, games)| {
        let seconds = options.get("seconds").map_or(Ok(20), |n| n.parse::<u64>());
        let seconds = seconds.ok().filter(|n| (2..=3600).contains(n));
        let seconds = seconds.ok_or("--seconds is a number from 2 to 3600")?;
        if games.is_empty() {
            return Err("name one or more games".to_owned());
        }
        let mut all_same = true;
        for game in games {
            let name = Path::new(&game).file_name().unwrap_or_default().to_string_lossy();
            // As forge-sweep: what is named as the console maker's own is never opened
            let lower = name.to_lowercase();
            if lower.contains("[bios]") || lower.contains("(enhancement chip)") {
                return Err(format!(
                    "{name}: its name says that it is no game, so it is not opened"
                ));
            }
            let found = steady_one(lab, Path::new(&game), seconds);
            all_same &= found.as_ref().is_ok_and(|f| f.starts_with("the same"));
            println!("{name}: {}", found.unwrap_or_else(|why| why));
        }
        Ok(all_same)
    });
    match checked {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{}-lab: {why}", lab.emulator);
            ExitCode::from(2)
        }
    }
}

/// `boards [--out DIR] [--all]`: what the runs found of their boards, one line each, with the SHA-1
/// that the core's table is keyed by. Without `--all`, only those that `notable` picks.
pub fn boards(lab: &Lab, args: &[String], notable: fn(&Value) -> bool) -> ExitCode {
    let all = args.iter().any(|arg| arg == "--all");
    let args: Vec<String> = args.iter().filter(|arg| *arg != "--all").cloned().collect();
    let out = match options(&args, &["out"]) {
        Ok((options, plain)) if plain.is_empty() => {
            options.get("out").map_or_else(|| PathBuf::from("local/lab"), PathBuf::from)
        }
        Ok(_) => {
            eprintln!("{}-lab: boards takes no games, only --out DIR and --all", lab.emulator);
            return ExitCode::from(2);
        }
        Err(why) => {
            eprintln!("{}-lab: {why}", lab.emulator);
            return ExitCode::from(2);
        }
    };
    let read = |path: PathBuf| -> Option<Value> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    };
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&out)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|folder| folder.join(FILE).is_file())
        .collect();
    folders.sort();
    let (mut shown, mut runs) = (0, 0);
    for folder in folders {
        let (Some(found), Some(record)) =
            (read(folder.join(FILE)), read(folder.join("sweep.json")))
        else {
            continue;
        };
        runs += 1;
        if !all && !notable(&found["board"]) {
            continue;
        }
        shown += 1;
        let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        println!(
            "{}\t{}-{}\t{}\t{}\t{}",
            text(&found["sha1"]),
            text(&record["id"]),
            text(&record["release"]),
            text(&record["outcome"]),
            found["board"],
            text(&record["name"]),
        );
    }
    println!("{shown} of {runs} runs in {}", out.display());
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steady_script_presses_every_button_and_nothing_at_first() {
        let frames = 1200;
        assert!((1..=240).all(|frame| script(frame, frames) == Buttons::default()));
        let all = (1..=frames).map(|frame| script(frame, frames)).fold([false; 7], |all, b| {
            let now = [b.start, b.yes, b.no, b.right, b.left, b.up, b.down];
            std::array::from_fn(|i| all[i] | now[i])
        });
        assert_eq!(all, [true; 7]);
    }

    #[test]
    fn options_are_read_and_an_unknown_one_is_refused() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let (options, plain) = options(&args(&["a", "--seconds", "5", "b"]), &["seconds"]).unwrap();
        assert_eq!((options["seconds"].as_str(), plain), ("5", args(&["a", "b"])));
        assert!(super::options(&args(&["--second", "5"]), &["seconds"]).is_err());
        assert!(super::options(&args(&["--seconds"]), &["seconds"]).is_err());
    }
}
