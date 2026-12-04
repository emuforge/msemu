//! Savestates.

mod common;

use chip_sms_vdp::{Model, Vdp, Video};
use common::*;
use forge_state::{StateIo, Stateful};

fn save(vdp: &mut Vdp) -> Vec<u8> {
    let mut io = StateIo::save();
    vdp.state(&mut io);
    io.into_bytes()
}

fn load(vdp: &mut Vdp, bytes: Vec<u8>) -> Result<(), String> {
    let mut io = StateIo::load(bytes);
    vdp.state(&mut io);
    io.failed().map_or(Ok(()), |why| Err(why.to_string()))
}

/// A busy scene: tiles on every column, and sprites.
fn scene(model: Model) -> Rig {
    let mut rig = Rig::mode4(model, Video::Ntsc);
    rig.write(32, &solid(3));
    rig.write(64, &pattern(7, 0xA5));
    let names: Vec<u8> = (0..32 * 24).flat_map(|i| [(i % 3) as u8, 0]).collect();
    rig.write(NAMES, &names);
    rig.write(SPRITE_TILES, &solid(9));
    rig.write(SPRITES, &[40, 44, 0xD0]);
    rig.write(SPRITES + 0x80, &[40, 0, 44, 0]);
    rig
}

#[test]
fn a_state_saved_in_the_middle_of_a_line_goes_on_as_the_vdp_it_came_from() {
    for model in [Model::Sms1, Model::Sms2, Model::GameGear] {
        let mut rig = scene(model);
        rig.frame();
        let middle = rig.line_start(42) + 301;
        rig.vdp.run_to(middle);
        rig.vdp.write_data(0x77, middle);
        let bytes = save(&mut rig.vdp);
        let mut copy = Vdp::new(model, Video::Ntsc);
        load(&mut copy, bytes).unwrap();
        let end = rig.vdp.frame_end() + rig.vdp.frame_length();
        for vdp in [&mut rig.vdp, &mut copy] {
            vdp.write_control(0x07, middle + 500);
            vdp.write_control(0x88, middle + 600);
        }
        rig.vdp.run_to(end);
        copy.run_to(end);
        assert_eq!(rig.vdp.picture().pixels, copy.picture().pixels, "{model:?}");
        assert_eq!(rig.vdp.read_status(end + 1), copy.read_status(end + 1));
        assert_eq!(save(&mut rig.vdp), save(&mut copy));
    }
}

#[test]
fn a_state_saved_at_the_end_of_a_frame_has_that_frames_picture() {
    for sms_mode in [false, true] {
        let mut rig = scene(Model::GameGear);
        rig.vdp.set_sms_mode(sms_mode);
        let picture = rig.frame();
        let bytes = save(&mut rig.vdp);
        let mut copy = Vdp::new(Model::GameGear, Video::Ntsc);
        load(&mut copy, bytes).unwrap();
        assert_eq!(copy.picture().pixels, &picture[..]);
        assert_eq!(copy.sms_mode(), sms_mode);
    }
}

#[test]
fn a_state_of_another_chip_or_video_standard_is_refused() {
    let mut rig = scene(Model::Sms2);
    let bytes = save(&mut rig.vdp);
    assert!(load(&mut Vdp::new(Model::Sms2, Video::Pal), bytes.clone()).is_err());
    assert!(load(&mut Vdp::new(Model::Sms1, Video::Ntsc), bytes.clone()).is_err());
    assert!(load(&mut Vdp::new(Model::Sms2, Video::Ntsc), bytes).is_ok());
}

#[test]
fn a_damaged_state_is_refused() {
    let mut rig = scene(Model::Sms2);
    let mut bytes = save(&mut rig.vdp);
    // The code register, after the header (16), the chip (2), the mode (1), the memory, colours
    // (64), registers (11), five flags, the number, the pending flag and number, the pair flag and
    // the address (2).
    let code = 16 + 2 + 1 + 0x4000 + 64 + 11 + 5 + 1 + 1 + 1 + 1 + 2;
    assert_eq!(bytes[code], rig.vdp.code());
    bytes[code] = 9;
    let mut copy = Vdp::new(Model::Sms2, Video::Ntsc);
    assert!(load(&mut copy, bytes).is_err());
}

/// When this fails, what is in a state changed: give the section a new version, and still read
/// the one before.
#[test]
fn the_layout_of_a_state_is_the_one_of_its_version() {
    let mut io = StateIo::probe();
    let mut vdp = Vdp::new(Model::Sms2, Video::Ntsc);
    vdp.state(&mut io);
    assert_eq!(io.shape_hash(), 17392472044701188725);
}
