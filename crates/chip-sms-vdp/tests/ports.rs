//! The ports: the control pair, the address and code, the read buffer, registers and colour RAM.

mod common;

use chip_sms_vdp::{Model, Video};
use common::*;

#[test]
fn a_data_write_goes_to_the_address_which_then_counts_up() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.write(0x1234, &[1, 2, 3]);
    // Queued writes go into VRAM when drawing reaches their times.
    rig.vdp.run_to(rig.t);
    assert_eq!(&rig.vdp.vram()[0x1234..0x1237], &[1, 2, 3]);
    assert_eq!(rig.vdp.address(), 0x1237);
}

#[test]
fn the_address_wraps_from_3fff_to_0() {
    let mut rig = Rig::new(Model::Sms1, Video::Ntsc);
    rig.write(0x3FFF, &[7, 8]);
    rig.vdp.run_to(rig.t);
    assert_eq!(rig.vdp.vram()[0x3FFF], 7);
    assert_eq!(rig.vdp.vram()[0], 8);
}

#[test]
fn code_0_reads_ahead_and_a_data_read_gives_the_buffer_then_reads_the_next() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.write(0x100, &[10, 11, 12]);
    assert_eq!(rig.read(0x100, 3), vec![10, 11, 12]);
    assert_eq!(rig.vdp.address(), 0x104);
}

#[test]
fn other_codes_do_not_read_ahead_and_a_read_still_gives_the_buffer() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.write(0x200, &[5, 6]);
    // Code 1 at $200: no read ahead; the buffer still holds the last byte written.
    rig.control(0x00);
    rig.control(0x42);
    assert_eq!(rig.vdp.read_data(rig.t), 6);
    rig.t += STEP;
    assert_eq!(rig.vdp.read_data(rig.t), 5, "the read after it read $200");
}

#[test]
fn a_data_write_also_fills_the_read_buffer_for_vram_and_cram() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.write(0x300, &[0x5A]);
    assert_eq!(rig.vdp.read_data(rig.t), 0x5A);
    rig.t += STEP;
    rig.cram(0, &[0x21]);
    assert_eq!(rig.vdp.read_data(rig.t), 0x21);
}

#[test]
fn the_first_control_byte_sets_the_low_address_at_once_and_keeps_the_code() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.write(0x1100, &[]);
    rig.control(0x40);
    // A data write ends the pair; the address is $1140 and the code still a VRAM write.
    rig.vdp.write_data(0x99, rig.t);
    rig.vdp.run_to(rig.t);
    assert_eq!(rig.vdp.vram()[0x1140], 0x99);
}

#[test]
fn a_status_read_or_a_data_access_starts_the_control_pair_again() {
    for end in 0..3 {
        let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
        rig.control(0x12);
        match end {
            0 => {
                rig.status();
            }
            1 => {
                rig.vdp.read_data(rig.t);
            }
            _ => rig.vdp.write_data(0, rig.t),
        }
        rig.t += STEP;
        // The next pair is a whole one: register 7 = $34.
        rig.reg(7, 0x34);
        assert_eq!(rig.vdp.registers()[7], 0x34, "case {end}");
    }
}

#[test]
fn a_register_write_sets_the_address_too_and_registers_11_to_15_do_nothing() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.reg(8, 0x55);
    assert_eq!(rig.vdp.registers()[8], 0x55);
    assert_eq!(rig.vdp.address(), 0x0855);
    assert_eq!(rig.vdp.code(), 2);
    let before = rig.vdp.registers();
    for n in 11..16 {
        rig.reg(n, 0xFF);
    }
    assert_eq!(rig.vdp.registers(), before);
    // Bits 4 and 5 of the second byte do not choose the register.
    rig.control(0x77);
    rig.control(0xB9);
    assert_eq!(rig.vdp.registers()[9], 0x77);
}

#[test]
fn a_cram_write_on_the_master_system_is_one_byte_a_colour_at_the_address_mod_32() {
    let mut rig = Rig::new(Model::Sms1, Video::Ntsc);
    rig.cram(0x21, &[0x3F, 0x01]);
    assert_eq!(rig.vdp.cram()[1], 0x0FFF);
    assert_eq!(rig.vdp.cram()[2], 0x0005);
    // VRAM and CRAM share the one address.
    assert_eq!(rig.vdp.address(), 0x23);
}

#[test]
fn the_game_gear_writes_a_colour_on_odd_addresses_with_the_byte_latched_from_an_even_one() {
    let mut rig = Rig::new(Model::GameGear, Video::Ntsc);
    rig.cram(0x00, &[0xFF]);
    assert_eq!(rig.vdp.cram()[0], 0, "an even write only latches");
    rig.cram(0x21, &[0x0F]);
    assert_eq!(rig.vdp.cram()[0x10], 0x0FFF, "MacDonald's example: $0020 is now $0FFF");
    assert_eq!(rig.vdp.cram()[0], 0);
    rig.cram(0x02, &[0x34, 0x12]);
    assert_eq!(rig.vdp.cram()[1], 0x0234, "blue is the odd byte's low four bits");
    // The address wraps after $3F in this mode.
    rig.cram(0x3E, &[0x56, 0x07, 0x89, 0x0A]);
    assert_eq!(rig.vdp.cram()[31], 0x0756);
    assert_eq!(rig.vdp.cram()[0], 0x0A89);
}

#[test]
fn the_game_gear_in_sms_mode_takes_six_bit_colours_and_keeps_the_ones_set_before() {
    let mut rig = Rig::new(Model::GameGear, Video::Ntsc);
    rig.cram(0x00, &[0x21, 0x03]);
    rig.vdp.set_sms_mode(true);
    assert!(rig.vdp.sms_mode());
    assert_eq!(rig.vdp.cram()[0], 0x0321);
    rig.cram(0x21, &[0x0C]);
    assert_eq!(rig.vdp.cram()[1], 0x00F0);
    rig.vdp.set_sms_mode(false);
    assert_eq!(rig.vdp.cram()[1], 0x00F0);
}

#[test]
fn the_status_read_clears_its_flags_and_gives_them_once() {
    let mut rig = Rig::mode4(Model::Sms2, Video::Ntsc);
    rig.frame();
    rig.t = rig.line_start(200);
    assert_eq!(rig.status() & 0x80, 0x80);
    assert_eq!(rig.status() & 0x80, 0);
}

#[test]
fn queued_vram_and_cram_bursts_overflow_read_back_and_flush_on_savestate() {
    use forge_state::{StateIo, Stateful};

    // Burst > 128 bytes (exceeding queue capacity) and read back before explicit run_to.
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    let data: Vec<u8> = (0..200u8).map(|i| i.wrapping_mul(7).wrapping_add(3)).collect();
    rig.write(0x0500, &data);
    assert_eq!(rig.read(0x0500, data.len()), data);

    // Overwrite a queued address before flushing and confirm read-ahead sees latest queued value.
    rig.write(0x0510, &[0xAA]);
    rig.write(0x0510, &[0x55]);
    assert_eq!(rig.read(0x0510, 1), vec![0x55]);

    // Saving state flushes queued writes so reloading preserves them.
    rig.write(0x0600, &[0xDE, 0xAD]);
    rig.cram(0x03, &[0x2A]);
    let mut save_io = StateIo::save();
    rig.vdp.state(&mut save_io);
    let bytes = save_io.into_bytes();

    let mut restored = chip_sms_vdp::Vdp::new(Model::Sms2, Video::Ntsc);
    let mut load_io = StateIo::load(bytes);
    restored.state(&mut load_io);
    assert!(load_io.failed().is_none());
    assert_eq!(&restored.vram()[0x0600..0x0602], &[0xDE, 0xAD]);
    assert_eq!(restored.cram()[3], chip_sms_vdp::sms_colour(0x2A));
}
