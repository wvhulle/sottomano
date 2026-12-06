use sottomano_surfaces::glyph_icons::{
    icon_glyph::IconGlyph,
    phosphor::{Phosphor, Weight},
};

pub(super) fn unreadable_player_glyph() -> IconGlyph {
    Phosphor::MusicNotes(Weight::Regular).into()
}
