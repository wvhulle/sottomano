use iced::{Color, Theme};

use super::pointer_tracked_row::RowPointerPresence;
use crate::theming::{
    background_strong_color, primary_weak_color, primary_weak_text_color, secondary_text_color,
    text_color,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuRowEmphasis {
    Plain,
    Opened,
    Selected,
    Unavailable,
}

impl MenuRowEmphasis {
    #[must_use]
    pub fn text_color(self) -> fn(&Theme) -> Color {
        match self {
            MenuRowEmphasis::Plain | MenuRowEmphasis::Opened => text_color,
            MenuRowEmphasis::Selected => primary_weak_text_color,
            MenuRowEmphasis::Unavailable => secondary_text_color,
        }
    }

    #[must_use]
    pub fn secondary_glyph_color(self) -> fn(&Theme) -> Color {
        match self {
            MenuRowEmphasis::Plain | MenuRowEmphasis::Opened | MenuRowEmphasis::Unavailable => {
                secondary_text_color
            }
            MenuRowEmphasis::Selected => primary_weak_text_color,
        }
    }

    pub(super) fn background(
        self,
        theme: &Theme,
        pointer_presence: RowPointerPresence,
    ) -> Option<Color> {
        match (self, pointer_presence) {
            (MenuRowEmphasis::Selected, _) => Some(primary_weak_color(theme)),
            (MenuRowEmphasis::Opened, _)
            | (MenuRowEmphasis::Plain, RowPointerPresence::PointedAt) => {
                Some(background_strong_color(theme))
            }
            (MenuRowEmphasis::Plain, RowPointerPresence::NotPointedAt)
            | (MenuRowEmphasis::Unavailable, _) => None,
        }
    }
}
