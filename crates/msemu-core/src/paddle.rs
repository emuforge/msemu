//! The paddles: the Paddle Control HPD-200 that was sold in Japan, and the paddle that games outside
//! Japan look for.
//!
//! **The HPD-200** (SMS Power!'s "Paddle" page): the knob's position is a byte, 0 all the way
//! anticlockwise and 255 all the way clockwise, sent four bits at a time on up, down, left and
//! right (bit 0 on up). TR says which four: 0 for the low bits and 1 for the high ones, and a clock
//! inside the paddle changes it, half of the time each (games find the paddle by that). Its button
//! is TL, as the pad's button 1. Enri's schematic on that page has a 4 MHz crystal on the paddle's
//! chip (315-5243), and leaves TH unconnected. raphnet measured TR on an HPD-200 at 8 kHz ("DIY
//! SMS/MarkIII paddle controller", raphnet.net: "The signal on pin 9 has a frequency of 8 kHz").
//!
//! **The paddle outside Japan** was never sold. Games choose its four bits with TH, an output of
//! the console: low for the low bits and high for the high ones, and wait until TR follows (the
//! code of Out Run 3D that Maxim shows in SMS Power!'s forum topic "One more time: Paddle control",
//! and the page). raphnet built one that works with those games, and found that the knob has to be
//! read when TH falls; his timing drawing has TR follow TH.

use chip_sms_vdp::Video;

use crate::input::{Lines, TH, TL, TR};

/// The master clock in Hz, as whole numbers: 53.693175 MHz on NTSC, 53.203424 MHz on PAL (SMS
/// Power!'s "Clock Rate").
fn master_hz(video: Video) -> u128 {
    match video {
        Video::Ntsc => 53_693_175,
        Video::Pal => 53_203_424,
    }
}

/// Halves of the HPD-200's TR cycle in a second: 16,000, from raphnet's 8 kHz, which is the 4 MHz
/// crystal over 500 (guess: that measurement is of one paddle, rounded, and the divider in the
/// paddle's chip is not documented; the page's "50% duty cycle" makes both halves alike).
pub const HALVES_A_SECOND: u128 = 16_000;

/// Whether the HPD-200 sends its high four bits, with TR high, at `at` (in the VDP's input
/// clocks, the master clock over 5). Its clock runs by itself; at power on it is at the start of
/// a low half (guess: it has no reset and no document says).
#[must_use]
pub fn high_half(at: u64, video: Video) -> bool {
    let halves = u128::from(at) * 5 * HALVES_A_SECOND / master_hz(video);
    halves & 1 == 1
}

/// The lines that a paddle drives: the knob's high or low four bits, TR high with the high bits,
/// and TL low while its button is pressed. It leaves TH alone, which reads high.
#[must_use]
pub fn lines(knob: u8, high: bool, button: bool) -> Lines {
    let bits = if high { knob >> 4 } else { knob & 0x0F };
    bits | if button { 0 } else { TL } | if high { TR } else { 0 } | TH
}

#[cfg(test)]
mod tests {
    use super::*;

    /// VDP input clocks a second on NTSC.
    const SECOND: u64 = 53_693_175 / 5;

    #[test]
    fn the_hpd_200_changes_halves_16000_times_a_second() {
        let changes = (1..SECOND).step_by(37).fold((0, false), |(n, was), at| {
            let now = high_half(at, Video::Ntsc);
            (n + usize::from(now != was), now)
        });
        assert!((15_999..=16_000).contains(&changes.0), "{}", changes.0);
    }

    #[test]
    fn the_hpd_200_sends_the_low_bits_half_of_the_time() {
        // As games find it: 256 reads 40 Z80 cycles apart.
        for start in [0, 1_000, 77_777, 5_000_000] {
            let low = (0..256u64).filter(|n| !high_half(start + n * 40 * 3, Video::Ntsc)).count();
            assert!((0x60..=0xA0).contains(&low), "{low} of 256 from {start}");
        }
    }

    #[test]
    fn its_clock_is_its_own_and_not_the_console_s() {
        // A half is 62.5 µs on either: 671 VDP clocks on NTSC and 665 on PAL.
        assert!(!high_half(670, Video::Ntsc) && high_half(672, Video::Ntsc));
        assert!(!high_half(664, Video::Pal) && high_half(666, Video::Pal));
    }

    #[test]
    fn the_knob_is_sent_four_bits_at_a_time_with_tr_saying_which() {
        assert_eq!(lines(0xA5, false, false), 0x05 | TL | TH);
        assert_eq!(lines(0xA5, true, false), 0x0A | TL | TR | TH);
        assert_eq!(lines(0xA5, true, true), 0x0A | TR | TH);
    }
}
