use std::collections::BTreeSet;

const LIT_LEDS_PER_PLAYER: [&[u8]; 5] =
    [&[3], &[2, 4], &[1, 3, 5], &[1, 2, 4, 5], &[1, 2, 3, 4, 5]];

#[must_use]
pub fn playstation_player_number(lit_leds: &BTreeSet<u8>) -> Option<u8> {
    LIT_LEDS_PER_PLAYER
        .iter()
        .position(|pattern| pattern.iter().copied().eq(lit_leds.iter().copied()))
        .map(|index| u8::try_from(index + 1).expect("five player patterns fit in u8"))
}
