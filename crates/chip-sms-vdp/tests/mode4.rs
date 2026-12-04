//! Mode 4's background: tiles, their attributes, the scroll and its locks, the left column, the
//! taller pictures and the 315-5124's mask bits.

mod common;

use chip_sms_vdp::{Model, Video};
use common::*;

/// Name table entry at (column, row) for 192 lines.
fn entry(rig: &mut Rig, column: u16, row: u16, word: u16) {
    rig.write(NAMES + row * 64 + column * 2, &word.to_le_bytes());
}

#[test]
fn a_tile_shows_its_four_bit_planes_from_the_background_palette() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    // Tile 1: row 0 has colours 15, 3, 7, 8, 2, 0, 1, 12 (SMS Power!'s "Tiles" example).
    rig.write(32, &[0b1110_0010, 0b1110_1000, 0b1010_0001, 0b1001_0001]);
    entry(&mut rig, 0, 0, 1);
    let p = rig.frame();
    let got: Vec<u16> = (0..8).map(|x| px(&p, x, 0)).collect();
    let want: Vec<u16> = [15, 3, 7, 8, 2, 0, 1, 12].iter().map(|&c| bg(c)).collect();
    assert_eq!(got, want);
    // Colour 0 is the palette's colour 0, not the backdrop.
    assert_eq!(px(&p, 5, 0), bg(0));
    assert_ne!(bg(0), sp(0));
}

#[test]
fn the_palette_bit_flips_and_the_ninth_tile_bit_of_an_entry_work() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(0x100 * 32, &pattern(5, 0x80));
    entry(&mut rig, 1, 0, 0x100 | 0x800);
    entry(&mut rig, 2, 0, 0x100 | 0x200);
    let mut flipped = [0u8; 32];
    flipped[7 * 4] = 0xFF; // row 7, plane 0: colour 1
    rig.write(2 * 32, &flipped);
    entry(&mut rig, 3, 0, 0x002 | 0x400);
    let p = rig.frame();
    assert_eq!(px(&p, 8, 0), sp(5), "palette bit: the sprite palette");
    assert_eq!(px(&p, 9, 0), sp(0));
    assert_eq!(px(&p, 23, 0), bg(5), "horizontal flip: the dot is at the right");
    assert_eq!(px(&p, 16, 0), bg(0));
    assert_eq!(px(&p, 24, 0), bg(1), "vertical flip: row 7 on line 0");
    assert_eq!(px(&p, 24, 7), bg(0));
}

#[test]
fn coarse_x_scroll_counts_columns_back_from_32_and_fine_scroll_shows_the_backdrop_at_the_left() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &solid(1));
    rig.write(64, &solid(2));
    entry(&mut rig, 2, 0, 1);
    entry(&mut rig, 3, 0, 2);
    // X = $1D << 3: the first column drawn is 32 - $1D = 3 (MacDonald, section 9).
    rig.reg(8, 0x1D << 3);
    let p = rig.frame();
    assert!(row(&p, 0)[..8].iter().all(|&c| c == bg(2)));
    assert!(row(&p, 0)[248..].iter().all(|&c| c == bg(1)), "column 2 is the last");
    // Fine scroll 3: everything 3 dots right, and dots 0 to 2 are the backdrop.
    rig.reg(8, (0x1D << 3) | 3);
    rig.reg(7, 4);
    let p = rig.frame();
    assert!(row(&p, 0)[..3].iter().all(|&c| c == sp(4)));
    assert!(row(&p, 0)[3..11].iter().all(|&c| c == bg(2)));
}

#[test]
fn the_top_two_rows_lock_keeps_x_at_zero_for_lines_0_to_15() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &solid(1));
    for r in 0..3 {
        entry(&mut rig, 0, r, 1);
    }
    rig.reg(8, 8);
    rig.reg(0, 0x46);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 15), bg(1));
    assert_eq!(px(&p, 8, 15), bg(0));
    assert_eq!(px(&p, 8, 16), bg(1), "line 16 is scrolled");
}

#[test]
fn y_scroll_wraps_at_224_lines_and_the_right_columns_lock_keeps_it_at_zero() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &solid(1));
    entry(&mut rig, 0, 2, 1);
    entry(&mut rig, 24, 0, 1);
    // 240 is treated as 16: row 2 shows on line 0.
    rig.reg(9, 240);
    rig.reg(0, 0x86);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 0), bg(1));
    assert_eq!(px(&p, 0, 8), bg(0));
    assert_eq!(px(&p, 192, 0), bg(1), "column 24 is not scrolled");
    // Y = 208: line 32 + 208 = 240 goes round at 224 to 16, row 2.
    rig.reg(0, 0x06);
    rig.reg(9, 208);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 32), bg(1), "line 32 + 208 = 240, which is 16 past 224: row 2");
}

#[test]
fn a_y_scroll_write_during_the_picture_waits_for_the_next_frame() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &solid(1));
    entry(&mut rig, 0, 1, 1);
    rig.frame();
    rig.t = rig.line_start(100);
    rig.reg(9, 8);
    rig.vdp.run_to(rig.vdp.frame_end());
    let p = rig.vdp.picture().pixels.to_vec();
    assert_eq!(px(&p, 0, 8), bg(1), "this frame is not scrolled");
    let p = rig.frame();
    assert_eq!(px(&p, 0, 0), bg(1), "the next one is");
}

#[test]
fn an_x_scroll_write_shows_from_the_line_after_the_latch_at_h_counter_f3() {
    // The latch is at clock 678 of a line, for the next: a write there is taken, 3 clocks later not.
    for (offset, scrolled) in [(678, true), (681, false)] {
        let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
        rig.write(32, &solid(1));
        for r in 0..24 {
            entry(&mut rig, 0, r, 1);
        }
        rig.frame();
        let line = rig.line_start(50);
        rig.control(8);
        rig.vdp.write_control(0x88, line + offset);
        rig.vdp.run_to(rig.vdp.frame_end());
        let p = rig.vdp.picture().pixels.to_vec();
        assert_eq!(px(&p, 0, 50), bg(1));
        assert_eq!(px(&p, 0, 51) == bg(0), scrolled, "offset {offset}");
        assert_eq!(px(&p, 0, 52), bg(0));
    }
}

#[test]
fn the_left_column_mask_covers_dots_0_to_7_and_their_sprites_with_the_backdrop() {
    for model in [Model::Sms1, Model::Sms2] {
        let mut rig = Rig::mode4(model, Video::Ntsc);
        rig.write(32, &solid(1));
        entry(&mut rig, 0, 0, 1);
        rig.write(SPRITE_TILES, &solid(9));
        rig.write(SPRITES, &[0xFF, 0xD0]);
        rig.write(SPRITES + 0x80, &[4, 0]);
        rig.reg(7, 3);
        rig.reg(0, 0x26);
        let p = rig.frame();
        assert!(row(&p, 0)[..8].iter().all(|&c| c == sp(3)), "{model:?}");
        assert_eq!(px(&p, 8, 0), sp(9), "the sprite shows right of the column");
        assert_eq!(px(&p, 12, 0), bg(0));
    }
}

#[test]
fn a_priority_tile_hides_sprites_except_where_its_colour_is_0() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &pattern(1, 0xF0));
    entry(&mut rig, 0, 1, 1 | 0x1000);
    entry(&mut rig, 1, 1, 1);
    rig.write(SPRITE_TILES, &solid(9));
    // Two sprites at line 8: one on each column.
    rig.write(SPRITES, &[7, 7, 0xD0]);
    rig.write(SPRITES + 0x80, &[0, 0, 8, 0]);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 8), bg(1), "priority tile, colour 1: the tile");
    assert_eq!(px(&p, 4, 8), sp(9), "priority tile, colour 0: the sprite");
    assert_eq!(px(&p, 8, 8), sp(9), "no priority: the sprite");
}

#[test]
fn the_224_line_picture_has_its_name_table_at_x700_and_32_rows() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &solid(1));
    rig.write(64, &solid(2));
    rig.reg(2, 0xFF);
    rig.write(0x3700 + 27 * 64, &[1, 0]);
    rig.write(0x3700 + 31 * 64, &[2, 0]);
    rig.reg(1, 0x50);
    let p = rig.frame();
    assert_eq!(rig.vdp.picture().height, 224);
    assert_eq!(px(&p, 0, 216), bg(1));
    // Y = 32: line 216 + 32 = 248 is row 31, not row 3 again.
    rig.reg(9, 32);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 216), bg(2));
}

#[test]
fn the_240_line_picture_is_the_315_5246s_and_the_315_5124_shows_the_invalid_text_mode() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Pal);
    rig.reg(1, 0x48);
    rig.frame();
    assert_eq!(rig.vdp.picture().height, 240);
    let mut rig = Rig::mode4(Model::Sms1, Video::Pal);
    rig.reg(1, 0x48);
    rig.frame();
    assert_eq!(rig.vdp.picture().height, 192, "M3 alone does nothing on the 315-5124");
    rig.reg(1, 0x50);
    let p = rig.frame();
    assert_eq!(rig.vdp.picture().height, 192);
    // The invalid text mode: no tiles, the text colours from colour RAM, the backdrop around.
    assert_eq!(px(&p, 0, 0), sp(0));
}

#[test]
fn the_315_5124_ands_register_2s_bit_0_with_the_name_tables_row_bit_4() {
    for (model, mirrored) in [(Model::Sms1, true), (Model::Sms2, false)] {
        let mut rig = Rig::mode4(model, Video::Ntsc);
        rig.write(32, &solid(1));
        entry(&mut rig, 0, 0, 1);
        rig.reg(2, 0xFE);
        let p = rig.frame();
        assert_eq!(px(&p, 0, 0), bg(1));
        assert_eq!(px(&p, 0, 128) == bg(1), mirrored, "{model:?}: row 16 is row 0");
    }
}

#[test]
fn the_315_5124_ands_registers_3_and_4_with_the_tile_address() {
    for (model, masked) in [(Model::Sms1, true), (Model::Sms2, false)] {
        let mut rig = Rig::mode4(model, Video::Ntsc);
        // Tile 2 ($40) is colour 3 (planes 0 and 1); with register 3 = $FE, address bit 6 is
        // cleared for planes 0 and 1, which read tile 0 (all 0) instead.
        rig.write(64, &solid(3));
        entry(&mut rig, 0, 0, 2);
        rig.reg(3, 0xFE);
        let p = rig.frame();
        assert_eq!(px(&p, 0, 0) == bg(0), masked, "{model:?}");
    }
}

#[test]
fn with_the_display_off_the_picture_is_the_backdrop() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.write(32, &solid(1));
    entry(&mut rig, 0, 0, 1);
    rig.reg(7, 6);
    rig.reg(1, 0x00);
    let p = rig.frame();
    assert!(p.iter().all(|&c| c == sp(6)));
}

#[test]
fn a_colour_write_in_the_middle_of_a_line_shows_from_its_dot() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.frame();
    let line = rig.line_start(60);
    rig.control(0);
    rig.control(0xC0);
    // Dot 23 + 100 starts at clock 246: a write there is drawn from x = 100.
    rig.vdp.write_data(0x3F, line + 2 * (23 + 100));
    rig.vdp.run_to(rig.vdp.frame_end());
    let p = rig.vdp.picture().pixels.to_vec();
    assert_eq!(px(&p, 99, 60), bg(0));
    assert_eq!(px(&p, 100, 60), 0x0FFF);
    assert_eq!(px(&p, 0, 61), 0x0FFF);
}

#[test]
fn a_name_table_write_in_the_middle_of_a_line_changes_the_columns_read_after_it() {
    // Column 20 is read at dot 15 + 160 = 175, which starts at clock 350.
    for (at, early) in [(350, true), (351, false)] {
        let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
        rig.write(32, &solid(1));
        rig.frame();
        let line = rig.line_start(64);
        let address = NAMES + 8 * 64 + 20 * 2;
        rig.control(address as u8);
        rig.control(0x40 | (address >> 8) as u8);
        rig.vdp.write_data(1, line + at);
        rig.vdp.run_to(rig.vdp.frame_end());
        let p = rig.vdp.picture().pixels.to_vec();
        assert_eq!(px(&p, 160, 64) == bg(1), early, "clock {at}");
        assert_eq!(px(&p, 160, 65), bg(1));
    }
}

#[test]
fn the_picture_being_drawn_is_this_frames_above_the_beam_and_the_last_ones_below() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    // The frame before: background colour 0 is $33.
    rig.cram(0, &[0x33]);
    rig.frame();
    // This frame: background colour 0 is $11 from its start, and $22 from about x = 20 of line 100.
    rig.cram(0, &[0x11]);
    rig.t = rig.line_start(100) + 2 * (23 + 20) - 2 * STEP;
    rig.cram(0, &[0x22]);
    // The beam at x = 30 of line 120.
    let beam = rig.line_start(120) + 2 * (23 + 30);
    rig.vdp.run_to(beam);
    let drawing = rig.vdp.drawing();
    assert_eq!((drawing.width, drawing.height), (256, 192));
    let p = drawing.pixels;
    assert_eq!(px(p, 0, 0), colour(0x11));
    assert_eq!(px(p, 255, 99), colour(0x11));
    assert_eq!((px(p, 5, 100), px(p, 100, 100)), (colour(0x11), colour(0x22)));
    assert_eq!(px(p, 255, 119), colour(0x22));
    assert_eq!(px(p, 29, 120), colour(0x22), "left of the beam");
    assert_eq!(px(p, 30, 120), colour(0x33), "the frame before");
    assert_eq!(px(p, 0, 191), colour(0x33));
    // The finished picture is still the frame before.
    assert!(rig.vdp.picture().pixels.iter().all(|&c| c == colour(0x33)));
}

#[test]
fn the_game_gears_picture_being_drawn_is_256_dots_wide() {
    let mut rig = Rig::mode4(Model::GameGear, Video::Ntsc);
    rig.frame();
    let drawing = rig.vdp.drawing();
    assert_eq!((drawing.width, drawing.height, drawing.pixels.len()), (256, 192, 256 * 192));
    let picture = rig.vdp.picture();
    assert_eq!((picture.width, picture.height), (160, 144));
    // 224 lines on the 315-5378: as many rows.
    rig.reg(0, 0x06);
    rig.reg(1, 0x50);
    assert_eq!(rig.vdp.drawing().height, 224);
}
