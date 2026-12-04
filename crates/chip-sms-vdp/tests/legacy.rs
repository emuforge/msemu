//! TI's modes on Sega's chips: their colours, Graphics II's masks, text mode and sprites.

mod common;

use chip_sms_vdp::{Model, Video};
use common::*;

/// Graphics I with names at $1800, colours at $2000, patterns at 0, sprites at $1B00 and sprite
/// patterns at $3800, backdrop `backdrop`, the display on.
fn graphics1(model: Model, backdrop: u8) -> Rig {
    let mut rig = Rig::new(model, Video::Ntsc);
    for (r, v) in [(0, 0x00), (2, 0x06), (3, 0x80), (4, 0x00), (5, 0x36), (6, 0x07), (7, backdrop)]
    {
        rig.reg(r, v);
    }
    rig.write(0x1B00, &[0xD0]);
    rig.reg(1, 0x40);
    rig
}

#[test]
fn the_master_systems_show_tis_colours_as_fixed_colours_of_their_own() {
    for model in [Model::Sms1, Model::Sms2] {
        let mut rig = graphics1(model, 0x04);
        rig.write(8, &[0xF0; 8]);
        rig.write(0x2000, &[0xF2]);
        rig.write(0x1800, &[0, 1]);
        // Colour RAM is not used.
        rig.cram(0, &[0x15; 32]);
        let p = rig.frame();
        assert_eq!(px(&p, 8, 0), colour(0x3F), "{model:?}: white");
        assert_eq!(px(&p, 12, 0), colour(0x08), "{model:?}: medium green");
        assert_eq!(px(&p, 0, 0), colour(0x08), "pattern 0 is all colour 0's dots: medium green");
        rig.write(0x2000, &[0xF0]);
        let p = rig.frame();
        assert_eq!(
            px(&p, 12, 0),
            colour(0x10),
            "{model:?}: transparent shows the backdrop, dark blue"
        );
        assert_eq!(rig.vdp.picture().height, 192);
    }
}

#[test]
fn the_game_gear_shows_tis_colours_from_colour_ram_16_to_31() {
    let mut rig = graphics1(Model::GameGear, 0x04);
    rig.vdp.set_sms_mode(true);
    rig.cram(16, &(0..16).map(|i| i as u8 * 4).collect::<Vec<_>>());
    rig.write(0x2000 + 7, &[0xF2]);
    // Column 7, row 3 is in the window's top left corner (x 56, y 24).
    rig.write(0x1800 + 3 * 32 + 6, &[0; 2]);
    rig.write(0x1800 + 3 * 32 + 7, &[56]);
    rig.write(56 * 8, &[0xF0; 8]);
    rig.vdp.set_sms_mode(false);
    let p = rig.frame();
    assert_eq!(px(&p, 56, 24), colour(15 * 4));
    assert_eq!(px(&p, 60, 24), colour(2 * 4));
}

#[test]
fn graphics_ii_masks_its_tables_with_register_4_on_the_315_5124_only() {
    for (model, masked) in [(Model::Sms1, true), (Model::Sms2, false)] {
        let mut rig = graphics1(model, 0);
        rig.reg(0, 0x02);
        rig.reg(3, 0xFF);
        rig.reg(4, 0x00);
        rig.write(0x2000, &[0xF1; 0x1800]);
        // Name 0 of the second third has its pattern at $800; the first third's is at 0.
        rig.write(0x800, &[0xFF; 8]);
        let p = rig.frame();
        assert_eq!(px(&p, 0, 0), colour(0x00));
        assert_eq!(px(&p, 0, 64) == colour(0x00), masked, "{model:?}");
    }
}

#[test]
fn text_mode_draws_40_characters_of_6_dots_from_dot_6_in_register_7s_colours() {
    let mut rig = graphics1(Model::Sms2, 0xF4);
    rig.write(8, &[0xFC; 8]);
    rig.write(0x1800, &[1, 0, 1]);
    rig.reg(1, 0x50);
    let p = rig.frame();
    assert_eq!(px(&p, 5, 0), colour(0x10), "the border is the backdrop");
    assert!((6..12).all(|x| px(&p, x, 0) == colour(0x3F)));
    assert!((12..18).all(|x| px(&p, x, 0) == colour(0x10)));
    assert_eq!(px(&p, 18, 0), colour(0x3F));
    assert_eq!(px(&p, 246, 0), colour(0x10));
}

#[test]
fn tis_sprites_show_four_on_a_line_and_flag_the_fifths_number() {
    let mut rig = graphics1(Model::Sms2, 0);
    rig.write(0x3800, &[0xFF; 8]);
    let mut table = Vec::new();
    for i in 0..5u8 {
        table.extend([49, i * 20, 0, 15]);
    }
    table.push(0xD0);
    rig.write(0x1B00, &table);
    // The first frame looked the sprites up while the table was being written: its flags go, and
    // the frame flag, which keeps the fifth sprite flag from being set (TI data manual, 2.3.3).
    rig.frame();
    rig.t = rig.line_start(194);
    rig.status();
    let p = rig.frame();
    assert_eq!(px(&p, 60, 50), colour(0x3F));
    assert_eq!(px(&p, 80, 50), colour(0x00), "the fifth is not drawn");
    rig.t += 10;
    assert_eq!(rig.status() & 0x5F, 0x44);
}

#[test]
fn register_0s_early_clock_also_moves_tis_sprites_8_dots_left() {
    let mut rig = graphics1(Model::Sms2, 0);
    rig.write(0x3800, &[0xFF; 8]);
    rig.write(0x1B00, &[49, 100, 0, 15, 0xD0]);
    rig.reg(0, 0x08);
    let p = rig.frame();
    assert_eq!(px(&p, 92, 50), colour(0x3F));
    assert_eq!(px(&p, 100, 50), colour(0x00));
    // The early clock bit of the colour byte moves it 32 more.
    rig.write(0x1B03, &[0x8F]);
    let p = rig.frame();
    assert_eq!(px(&p, 60, 50), colour(0x3F));
}
