//! Colours: the Master System's six bits, and the fixed colours of TI's modes.

/// A Master System colour byte (`--BBGGRR`, MacDonald's "Sega Master System VDP documentation",
/// section 5) as `0x0BGR` with four bits each: each two-bit level `c` becomes `5c` (its two bits
/// twice), so that 0 is 0 and 3 is 15. The Game Gear keeps such a colour when it switches to its
/// own mode (section 5: "Switching between modes does not change any colors"), and 12-bit colours
/// of its own are `0x0BGR` already.
#[must_use]
pub const fn sms_colour(byte: u8) -> u16 {
    let r = (byte & 3) as u16;
    let g = ((byte >> 2) & 3) as u16;
    let b = ((byte >> 4) & 3) as u16;
    ((b * 5) << 8) | ((g * 5) << 4) | (r * 5)
}

/// The colour bytes that the 315-5124 and 315-5246 show for TI's colours 0 to 15 in TI's modes,
/// which do not use colour RAM: SMS Power!'s "Palette" page, "Master System/Mark III" table
/// (transparent and black $00, medium green $08, light green $0C, dark blue $10, light blue $30,
/// dark red $01, cyan $3C, medium red $02, light red $03, dark yellow $05, light yellow $0F, dark
/// green $04, magenta $33, gray $15, white $3F). MacDonald, section 14, says the same of the SMS 2:
/// "a hardwired palette that is independant of the colors defined in CRAM".
pub const TMS_COLOURS: [u8; 16] = [
    0x00, 0x00, 0x08, 0x0C, 0x10, 0x30, 0x01, 0x3C, 0x02, 0x03, 0x05, 0x0F, 0x04, 0x33, 0x15, 0x3F,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_is_fifteen_in_every_channel_and_one_level_is_five() {
        assert_eq!(sms_colour(0x3F), 0x0FFF);
        assert_eq!(sms_colour(0x00), 0x0000);
        assert_eq!(sms_colour(0x01), 0x0005);
        assert_eq!(sms_colour(0x08), 0x00A0);
        assert_eq!(sms_colour(0x30), 0x0F00);
    }
}
