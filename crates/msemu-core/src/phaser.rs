//! The Light Phaser's sensor: when TH is low, and when it falls.
//!
//! SMS Power!'s "Light Phaser" page: the trigger is TL and the light sensor TH, both inputs, and
//! each reads 0 while it is active ("pressed" or "light"). The sensor is focused on a small round
//! part of the screen, so on each line that crosses it, TH goes low when the beam reaches a lit
//! part of the circle and high again after it has passed; only the falling edge latches the H
//! counter (the page: "It is not possible to record the X coordinate of this 'right edge'
//! transition because it does not latch the HCounter"). Games light the screen for a frame and
//! poll TH, reading the V counter and the latched H counter while it is low.
//!
//! **What no document measures**, and is a guess here (`docs/hw/controllers.md`):
//!
//! - [`RADIUS`]: how large the circle is;
//! - [`LATENCY`]: how long after the beam the sensor answers;
//! - [`HOLD`]: how long TH stays low after the beam has left the lit dots;
//! - [`bright`]: how bright a dot has to be.
//!
//! The functions here are pure: the same picture, aim and time always give the same answer.

use chip_sms_vdp::{LINE, Picture, WIDTH};

/// The dot of a line that shows the picture's first column: the H counter is 0 there (FluBBa's
/// SMS VDP Test readme: the H counter is "the HClock (-47 -> 294) divided by 2", HClock 0 being
/// the picture's first dot; `chip-sms-vdp` counts dots from where the V counter changes, which
/// makes it dot 23, and a test checks it against that crate's H counter).
pub const FIRST_DOT: u64 = 23;

/// Dots in a line.
const DOTS: u64 = LINE / 2;

/// The radius of the round part of the screen that the sensor sees, in the picture's dots, across
/// and down alike (guess: the "Light Phaser" page only says "a small area" and "a circular
/// portion"; 8 dots is about 3 % of the picture's width).
pub const RADIUS: i32 = 8;

/// Dots between the beam lighting a dot and TH going low: about 7.5 µs (guess, from what games
/// do: no document measures it). The games tried take the circle's left edge, so only
/// `LATENCY - RADIUS` moves their shots. With 32 there, Gangster Town's screen for a name
/// (lettered boxes 24 dots wide, 8 apart) takes the box under the aim, edge to edge to within the
/// H counter's 2 dots; with 24, aims at a box's first 8 dots miss and the 8 dots after it still
/// take it, and with 40 a box is taken from 8 dots before it. Shooting Gallery, with 32, draws its
/// mark about 8 dots left of the aim.
pub const LATENCY: u64 = 40;

/// Dots that TH stays low after the beam has left the last lit dot of the circle on a line.
/// Furrtek's schematic of the Light Phaser has a stage named "stretch": C12 (4.7 nF) is charged
/// through R17 (47 ohm) while light is seen, and lets go through R16 (3.3 kohm), a time constant of
/// about 15.5 µs; Q7 lets TH go when C12 has fallen from about 4 V to about 0.6 V, about 1.9 time
/// constants, so about 29 µs, or 160 dots of 5.37 MHz (guess: our reading of the schematic, with
/// the transistors' voltages assumed and nothing measured).
pub const HOLD: u64 = 160;

/// Whether a dot of the picture, as `0x0BGR` with four bits each, is bright enough for the sensor:
/// red, green and blue together at least 20 of 45, so that white, yellow, cyan and light grey are,
/// and a single colour or dark grey is not (guess: the page only says that games show "a solid,
/// reasonably bright colour").
#[must_use]
pub fn bright(colour: u16) -> bool {
    (colour & 0x0F) + (colour >> 4 & 0x0F) + (colour >> 8 & 0x0F) >= 20
}

/// The first and the last lit dot that the sensor sees on a row of the picture, if it sees any.
/// Only dots up to `until` (a column of the picture) count, as the beam has not drawn the others
/// yet.
fn seen(picture: &Picture<'_>, (x, y): (u16, u16), row: i64, until: i64) -> Option<(i64, i64)> {
    let dy = row - i64::from(y);
    let radius = i64::from(RADIUS);
    if picture.width != WIDTH || !(0..picture.height as i64).contains(&row) || dy.abs() > radius {
        return None;
    }
    let half = (radius * radius - dy * dy).isqrt();
    let left = (i64::from(x) - half).max(0);
    let right = (i64::from(x) + half).min(WIDTH as i64 - 1).min(until);
    let dots = &picture.pixels[row as usize * WIDTH..][..WIDTH];
    let first = (left..=right).find(|&at| bright(dots[at as usize]))?;
    let last = (first..=right).rev().find(|&at| bright(dots[at as usize]))?;
    Some((first, last))
}

/// Where a time is: the frame's start, the line in the frame (0 the picture's first row) and the
/// dot in the line.
fn place(at: u64, frame_length: u64) -> (u64, i64, i64) {
    let start = at - at % frame_length;
    let within = at - start;
    (start, (within / LINE) as i64, (within % LINE / 2) as i64)
}

/// Whether the sensor sees light at `at`, so that TH is low: from [`LATENCY`] after the beam
/// reaches the first lit dot of the circle on a line, until [`HOLD`] dots after it passes the last
/// one, which can be on the line before.
#[must_use]
pub fn lit(picture: &Picture<'_>, aim: (u16, u16), frame_length: u64, at: u64) -> bool {
    let (_, line, dot) = place(at, frame_length);
    // This line, and the one before, whose hold can last into this one.
    [(line, dot), (line - 1, dot + DOTS as i64)].into_iter().any(|(row, dot)| {
        let until = dot - (FIRST_DOT + LATENCY) as i64;
        seen(picture, aim, row, until).is_some_and(|(_, last)| {
            until >= 0 && dot < last + (FIRST_DOT + LATENCY + 1 + HOLD) as i64
        })
    })
}

/// The time of a row's falling edge on TH in a frame, if it has one: where the beam reaches the
/// first lit dot, unless TH is still low from the row before.
fn edge(picture: &Picture<'_>, aim: (u16, u16), frame: u64, row: i64) -> Option<u64> {
    let (first, _) = seen(picture, aim, row, WIDTH as i64)?;
    let dot = first + (FIRST_DOT + LATENCY) as i64;
    let held = seen(picture, aim, row - 1, WIDTH as i64).is_some_and(|(_, last)| {
        last + (FIRST_DOT + LATENCY + 1 + HOLD) as i64 > dot + DOTS as i64
    });
    (!held).then(|| frame + row as u64 * LINE + 2 * dot as u64)
}

/// The last falling edge of TH from `from` until before `to`, if there is one: the time at which
/// the sensor latches the H counter.
#[must_use]
pub fn last_edge(
    picture: &Picture<'_>,
    aim: (u16, u16),
    frame_length: u64,
    from: u64,
    to: u64,
) -> Option<u64> {
    // A frame has every edge that there can be; an older one is never the last.
    let from = from.max(to.saturating_sub(frame_length));
    if from >= to {
        return None;
    }
    let (first_frame, ..) = place(from, frame_length);
    let rows = i64::from(aim.1) - i64::from(RADIUS)..=i64::from(aim.1) + i64::from(RADIUS);
    let mut last = None;
    let mut frame = first_frame;
    while frame < to {
        for row in rows.clone() {
            if let Some(at) = edge(picture, aim, frame, row)
                && (from..to).contains(&at)
            {
                last = Some(at);
            }
        }
        frame += frame_length;
    }
    last
}

#[cfg(test)]
mod tests {
    use chip_sms_vdp::h_counter_at_dot;

    use super::*;

    const FRAME: u64 = 262 * LINE;

    /// A picture of 192 rows, white where `lit` says so.
    fn picture(lit: impl Fn(usize, usize) -> bool) -> Vec<u16> {
        (0..WIDTH * 192).map(|at| if lit(at % WIDTH, at / WIDTH) { 0x0FFF } else { 0 }).collect()
    }

    fn of(pixels: &[u16]) -> Picture<'_> {
        Picture { pixels, width: WIDTH, height: 192 }
    }

    fn time(row: u64, dot: u64) -> u64 {
        row * LINE + 2 * dot
    }

    #[test]
    fn the_first_dot_is_where_the_h_counter_is_0() {
        assert_eq!(h_counter_at_dot(FIRST_DOT as u16), 0);
        assert_ne!(h_counter_at_dot(FIRST_DOT as u16 - 1), 0);
    }

    #[test]
    fn white_yellow_and_grey_are_bright_and_one_colour_or_dark_grey_is_not() {
        for colour in [0x0FFF, 0x00FF, 0x0AAA, 0x0FF0] {
            assert!(bright(colour), "{colour:03x}");
        }
        for colour in [0x000F, 0x00F0, 0x0F00, 0x0555, 0] {
            assert!(!bright(colour), "{colour:03x}");
        }
    }

    #[test]
    fn a_white_screen_lights_the_sensor_from_the_left_of_its_circle() {
        let pixels = picture(|_, _| true);
        let aim = (100, 50);
        let left = FIRST_DOT + LATENCY + 100 - RADIUS as u64;
        assert!(!lit(&of(&pixels), aim, FRAME, time(50, left) - 1));
        assert!(lit(&of(&pixels), aim, FRAME, time(50, left)));
        // Until HOLD after the circle's last dot.
        let gone = FIRST_DOT + LATENCY + 100 + RADIUS as u64 + 1 + HOLD;
        assert!(lit(&of(&pixels), aim, FRAME, time(50, gone) - 1));
        assert!(!lit(&of(&pixels), aim, FRAME, time(50, gone)));
        // Not on rows outside the circle.
        assert!(!lit(&of(&pixels), aim, FRAME, time(50 - RADIUS as u64 - 1, left + 4)));
        assert!(!lit(&of(&pixels), aim, FRAME, time(50 + RADIUS as u64 + 1, left + 4)));
    }

    #[test]
    fn a_dark_screen_never_lights_the_sensor() {
        let pixels = picture(|_, _| false);
        assert!((0..FRAME).step_by(7).all(|at| !lit(&of(&pixels), (128, 96), FRAME, at)));
        assert_eq!(last_edge(&of(&pixels), (128, 96), FRAME, 0, FRAME), None);
    }

    #[test]
    fn the_circle_s_rows_are_narrower_away_from_its_middle() {
        let pixels = picture(|_, _| true);
        let aim = (100, 50);
        let row = |dy: i64| (50 + dy) as u64;
        // At the top of the circle it is one dot wide.
        let top = FIRST_DOT + LATENCY + 100;
        assert!(!lit(&of(&pixels), aim, FRAME, time(row(-8), top) - 1));
        assert!(lit(&of(&pixels), aim, FRAME, time(row(-8), top)));
    }

    #[test]
    fn the_last_edge_is_on_the_circle_s_last_row_at_its_left() {
        let pixels = picture(|_, _| true);
        let aim = (100, 50);
        let edge = last_edge(&of(&pixels), aim, FRAME, 0, FRAME).expect("an edge");
        // The bottom row is one dot wide, at the aim's column.
        assert_eq!(edge, time(58, FIRST_DOT + LATENCY + 100));
        assert_eq!(u64::from(h_counter_at_dot(((edge % LINE) / 2) as u16)), 50 + LATENCY / 2);
        // Before the middle row's edge, the one of the row above.
        let middle = time(50, FIRST_DOT + LATENCY + 100 - RADIUS as u64);
        let before = last_edge(&of(&pixels), aim, FRAME, 0, middle).expect("an edge");
        assert_eq!(before, time(49, FIRST_DOT + LATENCY + 100 - 7));
        assert_eq!(last_edge(&of(&pixels), aim, FRAME, 0, middle + 1), Some(middle));
    }

    #[test]
    fn only_lit_dots_in_the_circle_make_an_edge() {
        // A white box right of the aim, inside the circle on the middle row only from x = 104.
        let pixels = picture(|x, y| x >= 104 && (48..=52).contains(&y));
        let aim = (100, 50);
        let to = time(51, 0);
        let edge = last_edge(&of(&pixels), aim, FRAME, time(50, 0), to);
        assert_eq!(edge, Some(time(50, FIRST_DOT + LATENCY + 104)));
        assert!(!lit(&of(&pixels), aim, FRAME, time(50, FIRST_DOT + LATENCY + 103)));
    }

    #[test]
    fn edges_are_found_in_the_next_frame_too() {
        let pixels = picture(|_, _| true);
        let aim = (10, 10);
        let from = FRAME - 100;
        let edge = last_edge(&of(&pixels), aim, FRAME, from, FRAME + time(11, 0));
        assert_eq!(edge, Some(FRAME + time(10, FIRST_DOT + LATENCY + 2)));
    }
}
