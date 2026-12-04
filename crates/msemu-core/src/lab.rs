//! What identifies a game, for the lab and for front ends that find games without turning a
//! console on.

/// What identifies the game in a cartridge's data: the SHA-1 of all of it, in lower case. These
/// cartridges have no header that a dumper added, so nothing is taken off. It is the same as the
/// loaded cartridge's `sha1`, and what the lab's `games.tsv` and the board tables are keyed by.
#[must_use]
pub fn identify(data: &[u8]) -> String {
    sha1_smol::Sha1::from(data).digest().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Cartridge;

    #[test]
    fn a_game_is_identified_by_the_sha1_of_its_data_as_its_cartridge_is() {
        assert_eq!(identify(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let data: Vec<u8> = (0..0x8000).map(|at| (at * 7) as u8).collect();
        assert_eq!(identify(&data), Cartridge::load(&data).unwrap().sha1());
    }
}
