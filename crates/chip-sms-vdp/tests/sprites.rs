//! Mode 4's sprites: where they show, eight on a line, the end of the list, sizes, zoom, the early
//! clock, overflow and collision, and the 315-5124's quirks.

mod common;

use chip_sms_vdp::{LINE, Model, Video};
use common::*;

/// A rig with sprite tile 256 of colour 9 and the sprites `(y, x)` in order, ended with $D0.
fn with_sprites(model: Model, sprites: &[(u8, u8)]) -> Rig {
    let mut rig = Rig::mode4(model, Video::Ntsc);
    rig.write(SPRITE_TILES, &solid(9));
    rig.write(SPRITE_TILES + 32, &solid(10));
    let ys: Vec<u8> = sprites.iter().map(|s| s.0).chain([0xD0]).collect();
    let xn: Vec<u8> = sprites.iter().flat_map(|s| [s.1, 0]).collect();
    rig.write(SPRITES, &ys);
    rig.write(SPRITES + 0x80, &xn);
    rig
}

/// The sprite dots of a row: where the picture shows sprite colour 9 or 10.
fn sprite_dots(p: &[u16], y: usize) -> Vec<usize> {
    let xs = if p.len() == 160 * 144 { 48..208 } else { 0..256 };
    xs.filter(|&x| px(p, x, y) == sp(9) || px(p, x, y) == sp(10)).collect()
}

#[test]
fn a_sprite_shows_on_the_line_after_its_position_and_8_lines_down() {
    let mut rig = with_sprites(Model::Sms2, &[(9, 100)]);
    let p = rig.frame();
    assert!(sprite_dots(&p, 9).is_empty());
    assert_eq!(sprite_dots(&p, 10), (100..108).collect::<Vec<_>>());
    assert_eq!(sprite_dots(&p, 17), (100..108).collect::<Vec<_>>());
    assert!(sprite_dots(&p, 18).is_empty());
}

#[test]
fn a_sprite_does_not_go_round_at_the_right_and_the_early_clock_moves_it_8_left() {
    let mut rig = with_sprites(Model::Sms2, &[(9, 252), (19, 4)]);
    let p = rig.frame();
    assert_eq!(sprite_dots(&p, 10), (252..256).collect::<Vec<_>>());
    rig.reg(0, 0x0E);
    let p = rig.frame();
    assert_eq!(sprite_dots(&p, 10), (244..252).collect::<Vec<_>>());
    assert_eq!(sprite_dots(&p, 20), (0..4).collect::<Vec<_>>(), "no going round at the left");
}

#[test]
fn only_eight_sprites_show_on_a_line_and_the_ninth_sets_the_overflow_flag_at_its_line_start() {
    let sprites: Vec<(u8, u8)> = (0..9).map(|i| (49, i * 16)).collect();
    let mut rig = with_sprites(Model::Sms2, &sprites);
    let p = rig.frame();
    assert_eq!(sprite_dots(&p, 50).len(), 64);
    assert!(sprite_dots(&p, 50).iter().all(|&x| x < 128));
    // The flag is set at H counter $F5 of line 50: seen from clock 3 of the line.
    rig.t = rig.vdp.frame_end() + 100 * LINE;
    rig.status();
    let line = rig.line_start(50);
    let mut early = rig.vdp.clone();
    assert_eq!(early.read_status(line + 2) & 0x40, 0);
    assert_eq!(rig.vdp.read_status(line + 3) & 0x40, 0x40);
}

#[test]
fn sprites_off_the_picture_still_count_and_overflow_is_not_flagged_in_the_border() {
    // Nine sprites off the right edge still overflow.
    let sprites: Vec<(u8, u8)> = (0..9).map(|_| (49, 255)).collect();
    let mut rig = with_sprites(Model::Sms2, &sprites);
    rig.frame();
    rig.t += 10;
    assert_eq!(rig.status() & 0x40, 0x40);
    // Nine at line 200, in the bottom border, do not.
    let sprites: Vec<(u8, u8)> = (0..9).map(|_| (199, 0)).collect();
    let mut rig = with_sprites(Model::Sms2, &sprites);
    rig.frame();
    rig.t = rig.line_start(195);
    rig.status();
    rig.t = rig.line_start(230);
    assert_eq!(rig.status() & 0x40, 0);
}

#[test]
fn overflow_is_flagged_with_the_display_off_and_collision_is_not() {
    let sprites: Vec<(u8, u8)> = (0..9).map(|_| (49, 10)).collect();
    let mut rig = with_sprites(Model::Sms2, &sprites);
    rig.reg(1, 0x00);
    rig.frame();
    rig.status();
    rig.t = rig.line_start(100);
    assert_eq!(rig.status() & 0x60, 0x40);
}

#[test]
fn d0_ends_the_list_in_192_line_mode_only() {
    let mut rig = with_sprites(Model::Sms2, &[(0xD0, 0), (49, 40)]);
    let p = rig.frame();
    assert!(sprite_dots(&p, 50).is_empty());
    rig.reg(1, 0x50);
    rig.reg(2, 0xFF);
    let p = rig.frame();
    assert_eq!(sprite_dots(&p, 50), (40..48).collect::<Vec<_>>(), "224 lines: $D0 is a position");
}

#[test]
fn tall_sprites_take_two_tiles_from_an_even_number() {
    let mut rig = with_sprites(Model::Sms2, &[(9, 0)]);
    rig.write(SPRITES + 0x81, &[1]);
    rig.reg(1, 0x42);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 10), sp(9), "tile 1 is read as tile 0");
    assert_eq!(px(&p, 0, 17), sp(9));
    assert_eq!(px(&p, 0, 18), sp(10), "the lower half is the next tile");
    assert_eq!(px(&p, 0, 25), sp(10));
    assert_ne!(px(&p, 0, 26), sp(10));
}

/// The widths of `n` zoomed sprites on line 50 of `model`.
fn zoomed_widths(model: Model, n: u8) -> Vec<usize> {
    let sprites: Vec<(u8, u8)> = (0..n).map(|i| (49, 48 + i * 20)).collect();
    let mut rig = with_sprites(model, &sprites);
    rig.reg(1, 0x41);
    let p = rig.frame();
    let dots = sprite_dots(&p, 50);
    let mut heights = sprite_dots(&p, 65);
    heights.retain(|&x| x < 56);
    assert_eq!(heights, (48..56).collect::<Vec<_>>(), "every sprite is 16 lines tall");
    (0..usize::from(n)).map(|i| dots.iter().filter(|&&x| (x - 48) / 20 == i).count()).collect()
}

#[test]
fn zoom_doubles_all_eight_sprites_on_the_315_5246_and_the_game_gear() {
    for model in [Model::Sms2, Model::GameGear] {
        assert_eq!(zoomed_widths(model, 8), vec![16; 8], "{model:?}");
        assert_eq!(zoomed_widths(model, 2), vec![16; 2], "{model:?}");
    }
}

#[test]
fn the_315_5124_widens_only_the_first_n_less_4_of_n_zoomed_sprites() {
    assert_eq!(zoomed_widths(Model::Sms1, 8), vec![16, 16, 16, 16, 8, 8, 8, 8]);
    assert_eq!(zoomed_widths(Model::Sms1, 6), vec![16, 16, 8, 8, 8, 8]);
    assert_eq!(zoomed_widths(Model::Sms1, 4), vec![8; 4]);
}

#[test]
fn the_first_sprite_in_the_table_shows_over_the_others() {
    let mut rig = with_sprites(Model::Sms2, &[(9, 0), (9, 4)]);
    rig.write(SPRITES + 0x83, &[1]);
    let p = rig.frame();
    assert_eq!(px(&p, 4, 10), sp(9));
    assert_eq!(px(&p, 9, 10), sp(10));
}

#[test]
fn sprite_colour_0_is_transparent_and_does_not_collide() {
    let mut rig = with_sprites(Model::Sms2, &[(9, 0), (9, 0)]);
    rig.write(SPRITE_TILES, &[0; 32]);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 10), bg(0));
    rig.t += 10;
    assert_eq!(rig.status() & 0x20, 0);
}

#[test]
fn collision_at_x_83_is_seen_from_the_second_dot_of_h_counter_47() {
    // FluBBa's VDP Test, "Spr col correct HC": "colliding pixels at xpos 0x83 gives a HCount of
    // (second) 0x47". x = $83 is drawn at dot 23 + $83 = 154; H counter $47 is dots 165 and 166.
    let mut rig = with_sprites(Model::Sms2, &[(99, 0x83), (99, 0x83)]);
    rig.frame();
    rig.t += 10;
    rig.status();
    let line = rig.line_start(100);
    assert_eq!(chip_sms_vdp::h_counter_at_dot(165), 0x47);
    assert_eq!(chip_sms_vdp::h_counter_at_dot(166), 0x47);
    let mut early = rig.vdp.clone();
    assert_eq!(early.read_status(line + 2 * 166) & 0x20, 0, "not by dot 165");
    assert_eq!(rig.vdp.read_status(line + 2 * 166 + 1) & 0x20, 0x20, "in dot 166");
}

#[test]
fn sprites_collide_behind_priority_tiles_and_in_the_border() {
    let mut rig = with_sprites(Model::Sms2, &[(9, 0), (9, 0)]);
    rig.write(32, &solid(1));
    rig.write(NAMES + 64, &[1, 0x10]);
    let p = rig.frame();
    assert_eq!(px(&p, 0, 10), bg(1));
    rig.t += 10;
    assert_eq!(rig.status() & 0x20, 0x20);
    // At V counter 220, in the border: after the jump from $DA to $D5, line 226.
    let mut rig = with_sprites(Model::Sms2, &[(219, 0), (219, 0)]);
    rig.frame();
    rig.t = rig.line_start(226);
    rig.status();
    rig.t = rig.line_start(227);
    assert_eq!(rig.status() & 0x20, 0x20);
}

#[test]
fn the_315_5124_ands_register_5s_bit_0_with_the_position_and_tile_bytes_address() {
    for (model, masked) in [(Model::Sms1, true), (Model::Sms2, false)] {
        let mut rig = with_sprites(model, &[(9, 100)]);
        // Masked, sprite 0's pair is read from $3F00 and $3F01: x = 9 and tile $D0 (+256), which
        // is given colour 9 here too.
        rig.write(SPRITE_TILES + 0xD0 * 32, &solid(9));
        rig.reg(5, 0xFE);
        let p = rig.frame();
        let x = if masked { 9 } else { 100 };
        assert_eq!(sprite_dots(&p, 10), (x..x + 8).collect::<Vec<_>>(), "{model:?}");
    }
}

#[test]
fn the_315_5124_ands_register_6s_low_bits_with_the_sprite_tile_address() {
    for (model, masked) in [(Model::Sms1, true), (Model::Sms2, false)] {
        let mut rig = with_sprites(model, &[(9, 100)]);
        // Tile 64 + 256 is colour 10; with register 6 = $FE, address bit 11 is cleared and tile
        // 256 (colour 9) is read.
        rig.write(SPRITE_TILES + 64 * 32, &solid(10));
        rig.write(SPRITES + 0x81, &[64]);
        rig.reg(6, 0xFE);
        let p = rig.frame();
        let want = if masked { sp(9) } else { sp(10) };
        assert_eq!(px(&p, 100, 10), want, "{model:?}");
    }
}

#[test]
fn the_game_gear_counts_sprites_outside_its_window_for_the_eight() {
    let sprites: Vec<(u8, u8)> = (0..8).map(|_| (49, 0)).chain([(49, 100)]).collect();
    let mut rig = with_sprites(Model::GameGear, &sprites);
    rig.frame();
    rig.t += 10;
    assert_eq!(rig.status() & 0x40, 0x40);
}
