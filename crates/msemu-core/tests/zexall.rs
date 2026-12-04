//! Runs ZEXDOC and ZEXALL for the Master System (<https://github.com/maxim-zhao/zexall-sms>,
//! release v0.21, GPL-2.0) on a whole Master System, to their end.
//!
//! They are not in the repository (`docs/development.md`, "Test programs", says how to fetch them).
//! `SEGA8_TESTS` is the folder that has them as `zexall-sms/0.21/zexdoc.sms` and `zexall.sms`.
//! Without it these tests say "Not run" and pass, and so they do in a debug build, where they would
//! take hours. Each takes a few minutes in release:
//!
//! ```sh
//! SEGA8_TESTS=~/emuforge/sega8-bench/tests \
//!   cargo test --release -p msemu-core --test zexall -- --nocapture
//! ```
//!
//! The programs print what they find on the screen, to the SDSC debug console, and as ASCII to the
//! cartridge's RAM from $8000 (their README). The cartridge's RAM is what the core gives as its
//! battery, so the tests read the text there, with no window: each test's line ends in "OK", or
//! shows its CRC and the one recorded on a Master System. ZEXDOC leaves out flags 3 and 5, ZEXALL
//! checks them too. The flags after `SCF` and `CCF` differ between Z80s, and the programs only show
//! them as counts, which `forge-z80`'s z80test checks.

use std::path::PathBuf;

use msemu_core::{Console, Machine, Settings};

/// Where the release is, if `SEGA8_TESTS` names a folder that has it.
fn release() -> Option<PathBuf> {
    let folder = PathBuf::from(std::env::var_os("SEGA8_TESTS")?).join("zexall-sms/0.21");
    folder.is_dir().then_some(folder)
}

/// Frames that a run may take before it counts as stuck, about 2.8 hours of a Master System. On
/// msemu ZEXDOC ends after 267,600 frames and ZEXALL after 316,800 (74 and 88 minutes).
const LIMIT: u32 = 600_000;

/// How many tests with a CRC each program has.
const TESTS: usize = 79;

/// Runs one program to "Tests complete" and gives its text from the cartridge's RAM.
fn run(name: &str, sha1: &str) -> Option<String> {
    if cfg!(debug_assertions) {
        println!("Not run: {name} takes too long in a debug build; run it with --release");
        return None;
    }
    let Some(folder) = release() else {
        println!("Not run: SEGA8_TESTS has no zexall-sms/0.21 (docs/development.md)");
        return None;
    };
    let file = std::fs::read(folder.join(name)).expect("the program can be read");
    assert_eq!(
        sha1_smol::Sha1::from(&file).digest().to_string(),
        sha1,
        "{name} is release v0.21's"
    );
    let settings = Settings { console: Some(Console::MasterSystem), ..Settings::default() };
    let mut machine = Machine::load(&file, &settings).expect("the program loads");
    for frame in 1..=LIMIT {
        machine.run_frame([0, 0]);
        // Looking at the RAM every 10 seconds is enough.
        if frame % 600 == 0 {
            let text = text(&machine);
            if text.contains("Tests complete") {
                println!("{name}: done after {frame} frames\n{text}");
                return Some(text);
            }
        }
    }
    panic!("{name} did not end in {LIMIT} frames:\n{}", text(&machine));
}

/// The text in the cartridge's RAM, with its line ends as `\n`.
fn text(machine: &Machine) -> String {
    let ram = machine.battery().expect("the program uses the cartridge's RAM");
    ram.iter()
        .map(|&b| if b == 13 { '\n' } else { char::from(b) })
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The tests whose CRC was not the recorded one, and how many tests there were.
fn failures(text: &str) -> (Vec<String>, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut failed = Vec::new();
    let mut tests = 0;
    for (at, line) in lines.iter().enumerate() {
        if line.trim_end().ends_with(" OK") {
            tests += 1;
        } else if line.starts_with(" CRC ") {
            tests += 1;
            failed.push(format!("{}:{line}", lines[at - 1]));
        }
    }
    (failed, tests)
}

/// Checks the text of a finished run.
fn check(name: &str, text: &str) {
    assert!(text.contains("* SMS Mode 4"), "{name} found the Master System's VDP:\n{text}");
    let (failed, tests) = failures(text);
    assert_eq!(tests, TESTS, "{name} ran all its tests:\n{text}");
    // The counts of each flag after $1FFF runs of `SCF` and `CCF` (the README of v0.20): on a Z80
    // whose flags there are stable, each is 0 or $1FFF.
    let counts = text.split("SCF/CCF tests:").nth(1).expect("the counts are shown");
    let counts: Vec<&str> = counts.split_whitespace().take(24).collect();
    assert!(
        counts.iter().all(|&count| count == "0000" || count == "1fff"),
        "{name}: the flags after SCF and CCF are always the same: {counts:?}"
    );
    assert!(
        failed.is_empty(),
        "{name}: {} of {tests} failed:\n{}",
        failed.len(),
        failed.join("\n")
    );
}

#[test]
fn zexdoc_finds_every_crc_that_a_master_system_gives() {
    if let Some(text) = run("zexdoc.sms", "23e895db089b03d11ea7b448e3f61c4b427279b1") {
        check("zexdoc", &text);
    }
}

#[test]
fn zexall_finds_every_crc_that_a_master_system_gives_with_flags_3_and_5() {
    if let Some(text) = run("zexall.sms", "3cdb58bfe62d5374fd8d7cd3df35c2b4f806924c") {
        check("zexall", &text);
    }
}
