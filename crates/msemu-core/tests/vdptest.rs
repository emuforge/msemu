//! Runs FluBBa's SMS VDP Test 1.31 (<https://www.smspower.org/Homebrew/SMSVDPTest-SMS>, no licence
//! stated) on each Master System, and reads its result pages from the picture.
//!
//! It is not in the repository (`docs/development.md`, "Test programs", says how to fetch it).
//! `SEGA8_TESTS` is the folder that has it as `vdptest/1.31/VDPTEST.sms`. Without it these tests say
//! "Not run" and pass. It takes a few seconds:
//!
//! ```sh
//! SEGA8_TESTS=~/emuforge/sega8-bench/tests cargo test --release -p msemu-core --test vdptest
//! ```
//!
//! The program shows a menu; button 1 starts its first entry, "SMS VDP Test", which shows three
//! pages of results (data port, misc timing, sprites), each left with a button, then the X scroll
//! page, which is for the eye. Each result row ends in "Ok." or "Error." at the same column, so a
//! row is told by how wide its last word is, with no font. The rows are named as the program's
//! readme names them. Only the program's readme was read, not its source.
//!
//! The Game Gear shrinks the Master System's picture, which this way of reading cannot read; on it
//! the pages show the same as on the Master System (looked at by eye, `docs/hw/vdp.md`).

use std::path::PathBuf;

use msemu_core::input::button;
use msemu_core::{Console, Machine, Settings, Video};

/// The program, if `SEGA8_TESTS` names a folder that has it.
fn program() -> Option<Vec<u8>> {
    let Some(folder) = std::env::var_os("SEGA8_TESTS") else {
        println!("Not run: SEGA8_TESTS is not set (docs/development.md)");
        return None;
    };
    let path = PathBuf::from(folder).join("vdptest/1.31/VDPTEST.sms");
    let Ok(file) = std::fs::read(&path) else {
        println!("Not run: {} is not there (docs/development.md)", path.display());
        return None;
    };
    let sha1 = sha1_smol::Sha1::from(&file).digest().to_string();
    assert_eq!(sha1, "1c0eff6a26ce5aab5a89ec55b21e586540d9fc75", "VDPTEST.sms is version 1.31's");
    Some(file)
}

/// The rows of the data page, in order.
const DATA: [&str; 19] = [
    "Normal read/write",
    "Read after code1 wr",
    "Read after code2 wr",
    "Read after code3 wr",
    "Write after code0 wr",
    "Write after code2 wr",
    "Write after code3 wr",
    "Mixed read/write",
    "VRAM wr set VDPbuffer",
    "CRAM wr set VDPbuffer",
    "1byte wr sets rd adr",
    "1byte wr sets wr adr",
    "1byte wr keeps wr mode",
    "Address wraps at $3FFF",
    "VRAM & CRAM share adr",
    "Rd VDPCtrl reset latch",
    "Rd VDPData reset latch",
    "Wr VDPData reset latch",
    "Unused regs, no effect",
];

/// The rows of the misc page, in order.
const MISC: [&str; 16] = [
    "VCounter values",
    "HCounter keeps value",
    "HC change on TH 0->1",
    "HCounter correct",
    "VCounter chg time",
    "VDP Register mirrors",
    "VDP data mirrors",
    "VDP ctrl mirrors",
    "VCounter mirrors",
    "HCounter mirrors",
    "Frame IRQ VCount",
    "Frame IRQ HCount",
    "Line IRQ VCount",
    "Line IRQ HCount",
    "VINT flag HCount",
    "VINT flag keept",
];

/// The rows of the sprite page, in order.
const SPRITES: [&str; 20] = [
    "No sprite collision",
    "No disp, no spr col",
    "9th sprite no col",
    "Transp pixl, no col",
    "Offscreen X, no col",
    "Offscreen Y, col",
    "Sprite collision",
    "Colflag keept in vbl",
    "Spr col behind tile",
    "Spr col correct line",
    "Spr col many lines",
    "Spr col correct HC",
    "No sprite overflow",
    "No disp, spr ovr",
    "Offscreen Y, no ovr",
    "Sprite overflow",
    "Ovrflag keept in vbl",
    "Spr ovr correct line",
    "Spr ovr many lines",
    "Spr ovr correct HC",
];

/// The X scroll page, which shows a column that "should be straight".
const SCROLL: &str = "X-Scroll latchtime: column straight";

/// The rows that show "Error." on msemu, and why (`docs/hw/vdp.md`, "Testing on the whole machine").
///
/// - "HC change on TH 0->1", "VCounter chg time", "HCounter mirrors", "Spr col correct HC" and the
///   X scroll page's column (bent at line 113): msemu-core latches the H counter when TH goes from
///   1 to 0; the readme says from 0 to 1 ("Setting the TH pin to 0 and then 1 will latch"), and
///   with that all five pass (the last two find their place in the line by latching the H
///   counter).
/// - "Frame IRQ HCount", "Line IRQ HCount": the interrupts come where the readme puts them ($F3),
///   and these still fail; moving them a few dots either way does not help.
/// - "VINT flag HCount" and "Spr ovr correct HC": they pass with the frame and overflow flags one
///   Z80 cycle earlier, at the V counter's change, where the readme puts them one cycle after it.
const KNOWN: [&str; 4] =
    ["Frame IRQ HCount", "Line IRQ HCount", "VINT flag HCount", "Spr ovr correct HC"];

/// The pictures of the three result pages and of the X scroll page.
fn pages(file: &[u8], console: Console, video: Video) -> Vec<(Vec<u16>, usize)> {
    let settings = Settings { console: Some(console), video, ..Settings::default() };
    let mut machine = Machine::load(file, &settings).expect("the program loads");
    let mut pages = Vec::new();
    // The menu is up after 300 frames; each page is finished well within 900, and is looked at
    // just before the button that leaves it.
    for frame in 1..=3_400 {
        let held = if frame >= 300 && (frame - 300) % 900 < 6 { button::ONE } else { 0 };
        machine.run_frame([held, 0]);
        if matches!(frame, 1_199 | 2_099 | 2_999 | 3_400) {
            let picture = machine.picture();
            pages.push((picture.pixels.to_vec(), picture.width));
        }
    }
    pages
}

/// What each row of a page shows from text column `from` on: `Some(true)` for "Ok.", `Some(false)`
/// for "Error.", `None` for nothing. The words are told apart by their width in dots ("Ok." has 3
/// characters of 8 dots, "Error." 6); the colour of the page is that of its top-right dot.
fn rows(picture: &[u16], width: usize, from: usize, count: usize) -> Vec<Option<bool>> {
    let paper = picture[width - 1];
    (2..2 + count)
        .map(|row| {
            let lit: Vec<usize> = (from * 8..width)
                .filter(|&x| (row * 8..row * 8 + 8).any(|y| picture[y * width + x] != paper))
                .collect();
            let (first, last) = (lit.first()?, lit.last()?);
            Some(last - first < 32)
        })
        .collect()
}

/// The rows that do not show "Ok." on a page.
fn not_ok(picture: &[u16], width: usize, from: usize, names: &[&'static str]) -> Vec<&'static str> {
    let rows = rows(picture, width, from, names.len());
    names.iter().zip(rows).filter(|(_, ok)| *ok != Some(true)).map(|(name, _)| *name).collect()
}

/// Runs the program on a console and checks every row and the X scroll page.
fn check(file: &[u8], console: Console, video: Video) {
    let pages = pages(file, console, video);
    let [(data, width), (misc, _), (sprites, _), (scroll, _)] = &pages[..] else {
        panic!("four pages");
    };
    let width = *width;
    // On the data page the words start at text column 25, on the others at 23.
    let mut failed = not_ok(data, width, 25, &DATA);
    failed.extend(not_ok(misc, width, 23, &MISC));
    failed.extend(not_ok(sprites, width, 23, &SPRITES));
    // "Column should be straight": below the page's two lines of text, the first dot that is not
    // the page's colour is at the same place on every line.
    let paper = scroll[width - 1];
    let left: Vec<Option<usize>> =
        (24..192).map(|y| (0..width).find(|&x| scroll[y * width + x] != paper)).collect();
    assert!(left[0].is_some(), "{console:?}: the X scroll page has its column");
    if left.iter().any(|&x| x != left[0]) {
        failed.push(SCROLL);
    }
    assert_eq!(failed, KNOWN, "{console:?} {video:?}: the rows that are not \"Ok.\"");
}

#[test]
fn the_vdp_test_shows_ok_on_every_row_but_the_known_ones_on_each_master_system() {
    let Some(file) = program() else { return };
    for console in [Console::MasterSystem, Console::MasterSystem2, Console::MasterSystemJapan] {
        check(&file, console, Video::Ntsc);
    }
}

#[test]
fn the_vdp_test_shows_ok_on_every_row_but_the_known_ones_on_a_pal_master_system() {
    let Some(file) = program() else { return };
    for console in [Console::MasterSystem, Console::MasterSystem2] {
        check(&file, console, Video::Pal);
    }
}
