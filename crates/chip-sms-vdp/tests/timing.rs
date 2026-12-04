//! Time: the counters, the frame and line interrupts to the clock, frame lengths, and drawing late
//! giving the same as drawing dot by dot.

mod common;

use chip_sms_vdp::{LINE, Model, Vdp, Video};
use common::*;

#[test]
fn a_frame_is_262_lines_on_ntsc_and_313_on_pal_and_ends_after_its_picture() {
    for (video, lines) in [(Video::Ntsc, 262), (Video::Pal, 313)] {
        let mut vdp = Vdp::new(Model::Sms2, video);
        assert_eq!(vdp.lines(), lines);
        let first = vdp.frame_end();
        assert_eq!(first, 192 * LINE);
        vdp.run_to(first);
        assert_eq!(vdp.frame_end() - first, lines * LINE);
    }
}

/// The V counter on each line of a frame of `height` lines.
fn v_counts(model: Model, video: Video, height: u16) -> Vec<u8> {
    let mut rig = Rig::new(model, video);
    rig.reg(0, 0x06);
    rig.reg(
        1,
        match height {
            224 => 0x10,
            240 => 0x08,
            _ => 0x00,
        },
    );
    let frame = rig.vdp.frame_length();
    (0..rig.vdp.lines()).map(|l| rig.vdp.v_counter(frame + l * LINE)).collect()
}

/// The runs of a V counter: (first, last) of each run of values one apart.
fn runs(counts: &[u8]) -> Vec<(u8, u8)> {
    let mut runs = vec![(counts[0], counts[0])];
    for pair in counts.windows(2) {
        if pair[1] == pair[0].wrapping_add(1) && pair[0] != 0xFF {
            runs.last_mut().unwrap().1 = pair[1];
        } else {
            runs.push((pair[1], pair[1]));
        }
    }
    runs
}

#[test]
fn the_v_counter_jumps_where_the_documents_say_for_each_height_and_standard() {
    let n = Video::Ntsc;
    let p = Video::Pal;
    assert_eq!(runs(&v_counts(Model::Sms2, n, 192)), [(0x00, 0xDA), (0xD5, 0xFF)]);
    assert_eq!(runs(&v_counts(Model::Sms2, n, 224)), [(0x00, 0xEA), (0xE5, 0xFF)]);
    assert_eq!(runs(&v_counts(Model::Sms2, n, 240)), [(0x00, 0xFF), (0x00, 0x05)]);
    assert_eq!(runs(&v_counts(Model::Sms2, p, 192)), [(0x00, 0xF2), (0xBA, 0xFF)]);
    assert_eq!(runs(&v_counts(Model::Sms2, p, 224)), [(0x00, 0xFF), (0x00, 0x02), (0xCA, 0xFF)]);
    assert_eq!(runs(&v_counts(Model::Sms2, p, 240)), [(0x00, 0xFF), (0x00, 0x0A), (0xD2, 0xFF)]);
    // The 315-5124 has no taller picture.
    assert_eq!(runs(&v_counts(Model::Sms1, n, 224)), [(0x00, 0xDA), (0xD5, 0xFF)]);
}

#[test]
fn the_v_counter_changes_at_the_first_clock_of_a_line() {
    let mut vdp = Vdp::new(Model::Sms1, Video::Ntsc);
    assert_eq!(vdp.v_counter(10 * LINE - 1), 9);
    assert_eq!(vdp.v_counter(10 * LINE), 10);
}

#[test]
fn the_h_counter_keeps_the_value_latched_at_its_dot() {
    let mut vdp = Vdp::new(Model::Sms1, Video::Ntsc);
    let line = 5 * LINE;
    for (at, want) in
        [(0, 0xF4), (2 * 23, 0x00), (2 * 23 + 3, 0x00), (2 * 25, 0x01), (2 * 278, 0x7F)]
    {
        vdp.latch_h_counter(line + at);
        assert_eq!(vdp.h_counter(line + 600), want, "clock {at}");
    }
    vdp.latch_h_counter(line + 2 * 318);
    assert_eq!(vdp.h_counter(0), 0x93);
    vdp.latch_h_counter(line + 2 * 319);
    assert_eq!(vdp.h_counter(0), 0xE9);
    vdp.latch_h_counter(line + 2 * 339);
    assert_eq!(vdp.h_counter(0), 0xF3);
}

/// The first clock of line `line` of the first frame.
fn at_line(line: u64) -> u64 {
    line * LINE
}

#[test]
fn the_frame_interrupt_goes_out_at_h_counter_f3_of_the_line_after_the_picture() {
    for (r1, height) in [(0x60, 192), (0x70, 224), (0x68, 240)] {
        let mut rig = Rig::new(Model::Sms2, Video::Pal);
        rig.reg(0, 0x06);
        rig.reg(1, r1);
        let event = at_line(height) + 678;
        assert_eq!(rig.vdp.next_int(rig.t), event + 1, "{height}");
        let mut early = rig.vdp.clone();
        assert!(!early.int(event));
        assert!(rig.vdp.int(event + 1));
        assert!(rig.vdp.int(event + 5000), "it stays low until the status is read");
    }
}

#[test]
fn the_frame_flag_can_be_read_from_h_counter_f5_and_a_read_before_leaves_the_interrupt() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.reg(1, 0x20);
    let flag = at_line(193) + 3;
    let mut early = rig.vdp.clone();
    assert_eq!(early.read_status(flag - 1) & 0x80, 0);
    assert!(early.int(flag - 1), "the read before the flag leaves /INT low");
    assert_eq!(early.read_status(flag) & 0x80, 0x80);
    assert!(!early.int(flag));
    assert_eq!(rig.vdp.read_status(flag) & 0x80, 0x80);
    assert!(!rig.vdp.int(flag + 1));
    let next_frame = rig.vdp.frame_length() + at_line(192) + 678 + 1;
    assert_eq!(rig.vdp.next_int(flag + 1), next_frame);
}

#[test]
fn ie0_acts_as_a_switch_on_a_pending_frame_interrupt() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    assert_eq!(rig.vdp.next_int(0), u64::MAX);
    rig.t = at_line(200);
    assert!(!rig.vdp.int(rig.t));
    rig.reg(1, 0x20);
    assert!(rig.vdp.int(rig.t));
    assert_eq!(rig.vdp.next_int(rig.t), rig.t);
    rig.reg(1, 0x00);
    assert!(!rig.vdp.int(rig.t));
}

/// The lines whose end brings a line interrupt in one frame, with register 10 = `every` (261 is
/// the end of the frame before the one looked at).
fn line_interrupts(every: u8) -> Vec<u64> {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.reg(10, every);
    rig.reg(0, 0x16);
    // A frame to load the counter in the border, then one to look at, from its last line before.
    let frame = rig.vdp.frame_length();
    let mut lines = Vec::new();
    rig.vdp.read_status(frame - LINE);
    let mut t = frame - LINE + 1;
    loop {
        let next = rig.vdp.next_int(t);
        if next >= 2 * frame - LINE {
            break;
        }
        let mut before = rig.vdp.clone();
        assert!(next == t || !before.int(next - 1));
        assert!(rig.vdp.int(next));
        lines.push(next % frame / LINE);
        assert_eq!(next % LINE, 681, "at H counter $F3");
        rig.vdp.read_status(next);
        t = next + 1;
    }
    lines
}

#[test]
fn the_line_interrupt_comes_every_n_plus_1_lines_from_the_end_of_line_n_minus_1() {
    // With N = 0, at the end of the line before each of lines 0 to 192: the V counter that a
    // handler reads is the line's (FluBBa's VDP Test, "Line IRQ VCount").
    let every_line: Vec<u64> = [261].into_iter().chain(0..=191).collect();
    assert_eq!(line_interrupts(0), every_line);
    assert_eq!(line_interrupts(9), (0..=191).filter(|l| l % 10 == 8).collect::<Vec<_>>());
    assert_eq!(line_interrupts(0x61), vec![0x60]);
    assert_eq!(line_interrupts(191), vec![190]);
    assert_eq!(line_interrupts(192), vec![191]);
    assert!(line_interrupts(193).is_empty());
}

#[test]
fn a_write_to_register_10_waits_for_the_counter_to_be_loaded() {
    let mut rig = Rig::new(Model::Sms2, Video::Ntsc);
    rig.reg(10, 9);
    rig.reg(0, 0x16);
    rig.t = rig.vdp.frame_length() + at_line(2);
    rig.status();
    rig.reg(10, 0);
    assert_eq!(rig.vdp.next_int(rig.t), rig.vdp.frame_length() + at_line(8) + 681);
}

/// A small random number generator, so that the test is the same each time.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Data(u8),
    Control(u8),
    Read,
    Status,
    Latch,
    VCounter,
}

/// Accesses at random times over several frames: mostly memory and colour writes into the
/// tables, and register writes that change modes, heights, scroll, sizes and interrupts in the
/// middle of lines.
fn ops(seed: u64, frames: u64, frame: u64) -> Vec<(u64, Op)> {
    let mut random = Random(seed);
    let mut ops = Vec::new();
    let mut t = 0;
    let set = |ops: &mut Vec<(u64, Op)>, t: &mut u64, op| {
        ops.push((*t, op));
        *t += 36;
    };
    for (r, v) in [(0, 0x06), (2, 0xFF), (3, 0xFF), (4, 0xFF), (5, 0xFF), (6, 0xFF), (10, 3)] {
        set(&mut ops, &mut t, Op::Control(v));
        set(&mut ops, &mut t, Op::Control(0x80 | r));
    }
    set(&mut ops, &mut t, Op::Control(0));
    set(&mut ops, &mut t, Op::Control(0x40));
    for i in 0..0x4000u64 {
        let b = random.next() as u8;
        // Sprite positions mostly on the screen.
        let b = if (0x3F00..0x3F40).contains(&i) { b % 200 } else { b };
        set(&mut ops, &mut t, Op::Data(b));
    }
    set(&mut ops, &mut t, Op::Control(0));
    set(&mut ops, &mut t, Op::Control(0xC0));
    for _ in 0..64 {
        set(&mut ops, &mut t, Op::Data(random.next() as u8));
    }
    set(&mut ops, &mut t, Op::Control(0x60));
    set(&mut ops, &mut t, Op::Control(0x81));
    let end = t + frames * frame;
    while t < end {
        t += 1 + random.below(2500);
        match random.below(12) {
            0..=3 => {
                let address = [0x3800, 0x3F00, 0x3F80, 0x0000, 0x2000, 0x3700]
                    [random.below(6) as usize]
                    + random.below(0x200) as u16;
                let code = if random.below(4) == 0 { 0xC0 } else { 0x40 };
                ops.push((t, Op::Control(address as u8)));
                t += 1 + random.below(60);
                ops.push((t, Op::Control(code | ((address >> 8) as u8 & 0x3F))));
                for _ in 0..random.below(4) {
                    t += 1 + random.below(60);
                    ops.push((t, Op::Data(random.next() as u8)));
                }
            }
            4..=6 => {
                let (r, v) = match random.below(10) {
                    0 => (
                        0,
                        [0x06, 0x26, 0x16, 0x46, 0x86, 0x0E, 0x02, 0x00][random.below(8) as usize],
                    ),
                    1 => (
                        1,
                        [0x60, 0x61, 0x62, 0x63, 0x70, 0x68, 0x20, 0x50, 0x40, 0x58]
                            [random.below(10) as usize],
                    ),
                    2 => (7, random.next() as u8),
                    3 => (8, random.next() as u8),
                    4 => (9, random.next() as u8),
                    5 => (10, random.next() as u8),
                    6 => (2, random.next() as u8),
                    7 => (5, random.next() as u8 | 0x81),
                    8 => (6, random.next() as u8),
                    _ => (0, 0x16),
                };
                ops.push((t, Op::Control(v)));
                t += 1 + random.below(60);
                ops.push((t, Op::Control(0x80 | r)));
            }
            7 => ops.push((t, Op::Read)),
            8 => ops.push((t, Op::Latch)),
            9 => ops.push((t, Op::VCounter)),
            _ => ops.push((t, Op::Status)),
        }
    }
    ops
}

/// What a VDP gave: every read and `/INT`, and every finished picture.
fn play(vdp: &mut Vdp, ops: &[(u64, Op)], dot_by_dot: bool) -> (Vec<u64>, Vec<Vec<u16>>) {
    let mut reads = Vec::new();
    let mut pictures = Vec::new();
    let mut now = 0;
    for &(t, op) in ops {
        while vdp.frame_end() <= t {
            let end = vdp.frame_end();
            if dot_by_dot {
                while now < end {
                    now += 1;
                    vdp.run_to(now);
                }
            }
            vdp.run_to(end);
            pictures.push(vdp.picture().pixels.to_vec());
        }
        if dot_by_dot {
            while now < t {
                now += 1;
                vdp.run_to(now);
            }
        }
        reads.push(vdp.next_int(t));
        reads.push(u64::from(vdp.int(t)));
        match op {
            Op::Data(v) => vdp.write_data(v, t),
            Op::Control(v) => vdp.write_control(v, t),
            Op::Read => reads.push(u64::from(vdp.read_data(t))),
            Op::Status => reads.push(u64::from(vdp.read_status(t))),
            Op::Latch => {
                vdp.latch_h_counter(t);
                reads.push(u64::from(vdp.h_counter(t)));
            }
            Op::VCounter => reads.push(u64::from(vdp.v_counter(t))),
        }
        now = now.max(t);
    }
    (reads, pictures)
}

fn state(vdp: &mut Vdp) -> Vec<u8> {
    use forge_state::{StateIo, Stateful};
    let mut io = StateIo::save();
    vdp.state(&mut io);
    io.into_bytes()
}

#[test]
fn drawing_late_gives_the_same_pictures_reads_and_state_as_drawing_dot_by_dot() {
    let cases = [
        (1, Model::Sms1, Video::Ntsc, false),
        (2, Model::Sms1, Video::Pal, false),
        (3, Model::Sms2, Video::Ntsc, false),
        (4, Model::Sms2, Video::Pal, false),
        (5, Model::GameGear, Video::Ntsc, false),
        (6, Model::GameGear, Video::Ntsc, true),
        (7, Model::GameGear, Video::Pal, true),
    ];
    for (seed, model, video, sms_mode) in cases {
        let make = || {
            let mut vdp = Vdp::new(model, video);
            vdp.set_sms_mode(sms_mode);
            vdp
        };
        let ops = ops(seed, 5, make().frame_length());
        let mut lazy = make();
        let mut step = make();
        let (lazy_reads, lazy_pictures) = play(&mut lazy, &ops, false);
        let (step_reads, step_pictures) = play(&mut step, &ops, true);
        assert_eq!(lazy_reads, step_reads, "seed {seed}");
        assert_eq!(lazy_pictures.len(), step_pictures.len());
        for (i, (a, b)) in lazy_pictures.iter().zip(&step_pictures).enumerate() {
            assert!(a == b, "seed {seed}: picture {i} differs");
        }
        assert_eq!(state(&mut lazy), state(&mut step), "seed {seed}");
        // Something was drawn, and interrupts and flags were seen.
        let last = lazy_pictures.last().unwrap();
        assert!(last.iter().any(|&c| c != last[0]), "seed {seed}");
        assert!(lazy_reads.contains(&1), "seed {seed}");
    }
}
