//! The Game Gear's screen: its window in its own mode, and the shrunk picture in the Master
//! System's.

mod common;

use chip_sms_vdp::{Model, Vdp, Video};
use common::*;

#[test]
fn in_its_own_mode_the_game_gear_shows_the_middle_160_by_144() {
    let mut rig = Rig::mode4(Model::GameGear, Video::Ntsc);
    rig.write(32, &pattern(1, 0x80));
    // Column 6, row 3: x 48, y 24.
    rig.write(NAMES + 3 * 64 + 12, &[1, 0]);
    let p = rig.frame();
    let picture = rig.vdp.picture();
    assert_eq!((picture.width, picture.height), (160, 144));
    assert_eq!(p[0], bg(1));
    assert_eq!(p[1], bg(0));
    assert_eq!(p[160], bg(1));
}

#[test]
fn the_game_gears_window_does_not_move_with_the_taller_picture() {
    let mut rig = Rig::mode4(Model::GameGear, Video::Ntsc);
    rig.write(32, &pattern(1, 0x80));
    rig.write(0x3700 + 3 * 64 + 12, &[1, 0]);
    rig.reg(1, 0x50);
    let p = rig.frame();
    assert_eq!(rig.vdp.picture().height, 144);
    assert_eq!(p[0], bg(1));
}

/// A Game Gear in the Master System's mode, set up as `Rig::mode4`.
fn sms_mode() -> Rig {
    let mut vdp = Vdp::new(Model::GameGear, Video::Ntsc);
    vdp.set_sms_mode(true);
    Rig::mode4_on(vdp)
}

#[test]
fn in_sms_mode_a_192_line_picture_has_8_rows_of_backdrop_above_and_below() {
    let mut rig = sms_mode();
    rig.write(32, &solid(1));
    let names: Vec<u8> = (0..32 * 24).flat_map(|_| [1, 0]).collect();
    rig.write(NAMES, &names);
    rig.reg(7, 5);
    let p = rig.frame();
    assert_eq!(p.len(), 160 * 144);
    assert!(p[..8 * 160].iter().all(|&c| c == sp(5)));
    assert!(p[8 * 160..136 * 160].iter().all(|&c| c == bg(1)), "one colour stays that colour");
    assert!(p[136 * 160..].iter().all(|&c| c == sp(5)));
}

#[test]
fn in_sms_mode_three_dots_make_two_by_the_colour_stripes_from_dot_8() {
    let mut rig = sms_mode();
    rig.cram(1, &[0x3F]);
    // Column 1 (x 8 to 15): x 8 white, the rest colour 0 (black).
    rig.write(32, &pattern(1, 0x80));
    let names: Vec<u8> =
        (0..24).flat_map(|r| (0..32).flat_map(move |c| [u8::from(c == 1 && r < 24), 0])).collect();
    rig.write(NAMES, &names);
    let p = rig.frame();
    // A white dot alone lights red and green of the first screen dot only.
    assert_eq!(p[8 * 160], 0x00FF);
    assert_eq!(p[8 * 160 + 1], 0x0000);
}

#[test]
fn in_sms_mode_three_rows_make_two_two_thirds_of_the_nearer_and_one_third_of_the_middle() {
    let mut rig = sms_mode();
    rig.cram(1, &[0x3F]);
    // Line 0 white, lines 1 and 2 black.
    let mut tile = [0u8; 32];
    tile[0] = 0xFF;
    rig.write(32, &tile);
    let names: Vec<u8> = (0..32).flat_map(|_| [1, 0]).collect();
    rig.write(NAMES, &names);
    let p = rig.frame();
    // Row 8 of the screen is 2/3 of line 0; row 9 has none of it.
    assert_eq!(p[8 * 160 + 2], 0x0AAA);
    assert_eq!(p[9 * 160 + 2], 0x0000);
}
