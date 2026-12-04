//! The controllers on a whole console, with small programs of our own that read them as games do
//! and keep what they read in the cartridge's RAM, which the core gives as its battery.
//!
//! The programs are Z80 code written here from the Z80's opcodes. Each starts the same: interrupts
//! off, a stack, and the cartridge's RAM at $8000 (Sega's mapper: bit 3 of $FFFC).

use msemu_core::input::button;
use msemu_core::phaser::{LATENCY, RADIUS};
use msemu_core::{Console, Device, Eye, Machine, Settings};

/// `di`, `ld sp,$DFF0`, and `ld a,$08 : ld ($FFFC),a`.
const START: [u8; 9] = [0xF3, 0x31, 0xF0, 0xDF, 0x3E, 0x08, 0x32, 0xFC, 0xFF];

/// A cartridge of 32 KB with `code` after [`START`].
fn cartridge(code: &[u8]) -> Vec<u8> {
    let mut rom = vec![0; 0x8000];
    rom[..START.len()].copy_from_slice(&START);
    rom[START.len()..][..code.len()].copy_from_slice(code);
    rom
}

fn machine(code: &[u8], console: Console) -> Machine {
    let settings = Settings { console: Some(console), ..Settings::default() };
    Machine::load(&cartridge(code), &settings).expect("the program loads")
}

/// What the program wrote from $8000.
fn kept(machine: &Machine) -> &[u8] {
    machine.battery().expect("the program wrote to the cartridge's RAM")
}

/// `ld hl,$8000 : ld b,0`, then 256 times `in a,($dc) : ld (hl),a : inc hl` (37 cycles each), then
/// `jr $`.
const READ_DC_256: [u8; 13] =
    [0x21, 0x00, 0x80, 0x06, 0x00, 0xDB, 0xDC, 0x77, 0x23, 0x10, 0xFA, 0x18, 0xFE];

#[test]
fn the_hpd_200_sends_its_knob_four_bits_at_a_time_and_tr_says_which() {
    let mut machine = machine(&READ_DC_256, Console::MasterSystemJapan);
    machine.plug(0, Device::Paddle);
    machine.turn(0, 0xA5);
    machine.run_frame([0, 0]);
    let samples = &kept(&machine)[..256];
    let mut changes = 0;
    for (at, &sample) in samples.iter().enumerate() {
        let high = sample & 0x20 != 0;
        assert_eq!(sample & 0x0F, if high { 0x0A } else { 0x05 }, "sample {at}: {sample:02x}");
        // TL (the button) is not pressed, and port B's up and down are a pad's.
        assert_eq!(sample & 0xD0, 0xD0, "sample {at}: {sample:02x}");
        changes += usize::from(at > 0 && (samples[at - 1] ^ sample) & 0x20 != 0);
    }
    // As games find it: TR is 0 in about half of 256 reads ("Paddle", "Detection").
    let low = samples.iter().filter(|&&sample| sample & 0x20 == 0).count();
    assert!((0x60..=0xA0).contains(&low), "{low}");
    // 256 reads of 37 cycles are 2.65 ms: 42 halves of 62.5 µs.
    assert!((41..=43).contains(&changes), "{changes}");
}

#[test]
fn the_paddle_s_button_is_tl() {
    let mut machine = machine(&READ_DC_256, Console::MasterSystemJapan);
    machine.plug(0, Device::Paddle);
    machine.run_frame([button::ONE, 0]);
    assert!(kept(&machine)[..256].iter().all(|&sample| sample & 0x10 == 0));
}

#[test]
fn the_export_paddle_sends_the_four_bits_that_th_chooses_and_tr_follows_th() {
    // 16 times: TH of port A out and low, read; TH out and high, read.
    let code = [
        0x21, 0x00, 0x80, 0x06, 0x10, // ld hl,$8000 : ld b,16
        0x3E, 0xDD, 0xD3, 0x3F, 0xDB, 0xDC, 0x77,
        0x23, // TH low, in a,($dc) : ld (hl),a : inc hl
        0x3E, 0xFD, 0xD3, 0x3F, 0xDB, 0xDC, 0x77, 0x23, // TH high, the same
        0x10, 0xEE, 0x18, 0xFE, // djnz, jr $
    ];
    let mut machine = machine(&code, Console::MasterSystem);
    machine.plug(0, Device::ExportPaddle);
    machine.turn(0, 0x3C);
    machine.run_frame([0, 0]);
    for pair in kept(&machine)[..32].chunks(2) {
        assert_eq!((pair[0] & 0x2F, pair[1] & 0x2F), (0x0C, 0x23), "{pair:02x?}");
    }
}

/// A program that makes the whole picture white (colour 0 of the background, with every tile 0
/// and the display on), writes $FF at $8002, waits until TH of port A is low, and keeps the V
/// counter at $8000 and the H counter at $8001.
fn phaser_program(colour: u8) -> Vec<u8> {
    vec![
        0x3E, 0x00, 0xD3, 0xBF, 0x3E, 0xC0, 0xD3, 0xBF, // colour RAM, address 0
        0x3E, colour, 0xD3, 0xBE, // colour 0
        0x3E, 0x04, 0xD3, 0xBF, 0x3E, 0x80, 0xD3, 0xBF, // register 0: mode 4
        0x3E, 0x40, 0xD3, 0xBF, 0x3E, 0x81, 0xD3, 0xBF, // register 1: the display on
        0x3E, 0xFF, 0x32, 0x02, 0x80, // ld a,$ff : ld ($8002),a
        0xDB, 0xDD, 0xE6, 0x40, 0x20, 0xFA, // in a,($dd) : and $40 : jr nz,-6
        0xDB, 0x7E, 0x32, 0x00, 0x80, // in a,($7e) : ld ($8000),a
        0xDB, 0x7F, 0x32, 0x01, 0x80, // in a,($7f) : ld ($8001),a
        0x18, 0xFE, // jr $
    ]
}

#[test]
fn the_light_phaser_sees_a_white_screen_first_at_the_top_of_its_circle_and_latches_h_there() {
    let mut machine = machine(&phaser_program(0x3F), Console::MasterSystem2);
    machine.plug(0, Device::Phaser);
    machine.aim(0, Some((100, 60)));
    for _ in 0..3 {
        machine.run_frame([0, 0]);
    }
    let [v, h, done] = kept(&machine)[..3] else { unreachable!() };
    assert_eq!(done, 0xFF);
    // The circle's top row is one dot wide, under the aim. The H counter is half of the dot from
    // the picture's first one ("HCounter test" in FluBBa's readme).
    assert_eq!(v, 60 - RADIUS as u8);
    assert_eq!(u64::from(h), (100 + LATENCY) / 2);
}

#[test]
fn the_light_phaser_does_not_see_a_dark_screen() {
    let mut machine = machine(&phaser_program(0x00), Console::MasterSystem2);
    machine.plug(0, Device::Phaser);
    machine.aim(0, Some((100, 60)));
    for _ in 0..3 {
        machine.run_frame([0, 0]);
    }
    assert_eq!(kept(&machine)[..3], [0, 0, 0xFF]);
}

#[test]
fn the_light_phaser_pointed_away_sees_nothing_and_its_trigger_is_tl() {
    let mut machine = machine(&READ_DC_256, Console::MasterSystem2);
    machine.plug(0, Device::Phaser);
    machine.aim(0, None);
    machine.run_frame([button::ONE, 0]);
    // TL low, and the directions and TR high: a phaser drives nothing else.
    assert!(kept(&machine)[..256].iter().all(|&sample| sample & 0x3F == 0x2F));
}

#[test]
fn the_mark_iii_s_ports_have_no_th_for_the_light_phaser() {
    let mut machine = machine(&phaser_program(0x3F), Console::MarkIii);
    machine.plug(0, Device::Phaser);
    machine.aim(0, Some((100, 60)));
    for _ in 0..3 {
        machine.run_frame([0, 0]);
    }
    assert_eq!(kept(&machine)[..3], [0, 0, 0xFF]);
}

#[test]
fn the_game_gear_has_no_controller_ports() {
    let mut machine = machine(&READ_DC_256, Console::GameGear);
    machine.plug(0, Device::Paddle);
    machine.turn(0, 0);
    machine.run_frame([0, 0]);
    assert!(kept(&machine)[..256].iter().all(|&sample| sample == 0xFF));
}

#[test]
fn the_glasses_say_which_eye_the_last_write_to_fff8_opened() {
    // ld a,1 : ld ($FFF9),a : jr $
    let code = [0x3E, 0x01, 0x32, 0xF9, 0xFF, 0x18, 0xFE];
    let mut machine = machine(&code, Console::MasterSystem);
    assert_eq!(machine.eye(), None);
    machine.run_frame([0, 0]);
    assert_eq!(machine.eye(), Some(Eye::Left));
    let code = [0x3E, 0xFE, 0x32, 0xF8, 0xFF, 0x18, 0xFE];
    let mut machine = self::machine(&code, Console::MasterSystem);
    machine.run_frame([0, 0]);
    assert_eq!(machine.eye(), Some(Eye::Right));
}

#[test]
fn a_state_keeps_what_the_export_paddle_read_and_the_glasses() {
    let code = [0x3E, 0x01, 0x32, 0xF8, 0xFF, 0x3E, 0xDD, 0xD3, 0x3F, 0x18, 0xFE];
    let mut machine = machine(&code, Console::MasterSystem);
    machine.plug(0, Device::ExportPaddle);
    machine.turn(0, 0x42);
    machine.run_frame([0, 0]);
    let state = machine.save_state();
    let mut other = self::machine(&code, Console::MasterSystem);
    other.load_state(&state).expect("the state loads");
    assert_eq!(other.eye(), Some(Eye::Left));
    assert_eq!(other.save_state(), state);
}
