//! What the Game Gear's screen shows of the VDP's picture.
//!
//! **In its own mode** it shows the 160 x 144 dots in the middle of the 256 x 192 picture
//! (MacDonald's "Sega Master System VDP documentation", section 14; SMS Power!'s "GG VDP" page), and
//! "it's resolution is fixed and does not change when the extended resolutions are used"
//! (section 6): rows 24 to 167 and columns 48 to 207, whatever the height.
//!
//! **In the Master System's mode** the VDP shrinks the picture to the screen:
//!
//! - Across: the first and last 8 columns are dropped, and each three of the other 240 dots make two
//!   of the screen's, by its colour stripes: red and green of the first and blue of the second, then
//!   red of the second and green and blue of the third (SMS Power!'s "Game Gear LCD" page; MacDonald,
//!   section 14, "using two RGB elements from each pixel of the LCD screen to represent a dot";
//!   Maxim's forum post "Game Gear SMS mode video scaling", 2007).
//! - Down: three rows become two. A 192-line picture has 8 rows of the backdrop colour above and
//!   below its 128 (Maxim's post: "the uppermost and lowermost 8 pixels of the GG screen are left
//!   blank"; the wiki page pads the picture with 13 rows of border to 218 for its 146-row screen,
//!   which is the same in the middle 144). A 224-line picture loses its first and last 4 rows (the
//!   wiki page drops 3 for its 146 rows; Maxim's post presumes 4 for 144).
//!
//!   How the three rows are mixed is not settled: benryves (same forum topic) saw light from one
//!   row spread over two or three of the screen's, gave weights he calls "a guess", and enik found
//!   that they do not fit every picture. Here the first of two screen rows is two thirds of the first
//!   row and one third of the second, and the second the other way round with the second and third
//!   (guess: weights by how much of each row falls in each screen row).
//!
//! The 240-line picture is not shown by the Game Gear (MacDonald, section 14; the wiki page says the
//! screen stops changing until the power is turned off). Here it is cropped as the 224-line one
//! (guess).

/// The Game Gear screen's dots in a row.
pub const GG_WIDTH: usize = 160;

/// The Game Gear screen's rows.
pub const GG_HEIGHT: usize = 144;

/// The VDP's picture's width.
const WIDTH: usize = crate::WIDTH;

/// Copies the Game Gear's own window from `picture` into `out`.
pub fn window(picture: &[u16], out: &mut [u16]) {
    for (y, row) in out.as_chunks_mut::<GG_WIDTH>().0.iter_mut().take(GG_HEIGHT).enumerate() {
        let from = (24 + y) * WIDTH + 48;
        row.copy_from_slice(&picture[from..from + GG_WIDTH]);
    }
}

/// Shrinks a picture of `active` rows into `out` as the Game Gear does in the Master System's mode,
/// with `backdrop` above and below a 192-line picture.
pub fn shrink(picture: &[u16], active: usize, backdrop: u16, out: &mut [u16]) {
    let (first_row, top, rows) = if active == 192 { (0, 8, 128) } else { (4, 0, 144) };
    out[..GG_WIDTH * GG_HEIGHT].fill(backdrop);
    let mut across = [[0u16; GG_WIDTH]; 3];
    for group in 0..rows / 2 {
        for (i, row) in across.iter_mut().enumerate() {
            let y = first_row + 3 * group + i;
            narrow(&picture[y * WIDTH..(y + 1) * WIDTH], row);
        }
        let y = top + 2 * group;
        for x in 0..GG_WIDTH {
            out[y * GG_WIDTH + x] = mix(across[0][x], across[1][x]);
            out[(y + 1) * GG_WIDTH + x] = mix(across[2][x], across[1][x]);
        }
    }
}

/// Makes 160 dots of a row of 256 by the screen's colour stripes.
fn narrow(row: &[u16], out: &mut [u16; GG_WIDTH]) {
    for j in 0..GG_WIDTH / 2 {
        let (a, b, c) = (row[8 + 3 * j], row[9 + 3 * j], row[10 + 3 * j]);
        out[2 * j] = (a & 0x0FF) | (b & 0xF00);
        out[2 * j + 1] = (b & 0x00F) | (c & 0xFF0);
    }
}

/// Two thirds of `near` and one third of `far`, in each colour, rounded.
fn mix(near: u16, far: u16) -> u16 {
    let mut out = 0;
    for shift in [0, 4, 8] {
        let a = (near >> shift) & 15;
        let b = (far >> shift) & 15;
        out |= ((2 * a + b + 1) / 3) << shift;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_dots_make_two_by_the_colour_stripes() {
        let mut row = [0u16; WIDTH];
        row[8] = 0x0FFF;
        let mut out = [0u16; GG_WIDTH];
        narrow(&row, &mut out);
        // A white dot alone lights red and green of the first screen dot only.
        assert_eq!(out[0], 0x00FF);
        assert_eq!(out[1], 0);
        row[8] = 0;
        row[9] = 0x0FFF;
        narrow(&row, &mut out);
        assert_eq!((out[0], out[1]), (0x0F00, 0x000F));
    }

    #[test]
    fn a_row_of_one_colour_stays_that_colour() {
        assert_eq!(mix(0x0ABC, 0x0ABC), 0x0ABC);
        assert_eq!(mix(0x000F, 0x0000), 0x000A);
    }
}
