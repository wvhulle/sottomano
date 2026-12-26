use corredo::theming::primary_text_color;

use crate::window_list::window_title::WindowTitle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WindowTileMarking {
    Marked,
    Unmarked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WindowSlotPresentation {
    Flat,
    InKeyedGroup,
    OutsideKeyedGroups,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotBackdrop {
    OpaqueTile,
    Bare,
}

impl WindowSlotPresentation {
    pub(super) fn slot_backdrop(self, tile_marking: WindowTileMarking) -> SlotBackdrop {
        match (self, tile_marking) {
            (WindowSlotPresentation::Flat, _) | (_, WindowTileMarking::Unmarked) => {
                SlotBackdrop::Bare
            }
            (
                WindowSlotPresentation::InKeyedGroup | WindowSlotPresentation::OutsideKeyedGroups,
                WindowTileMarking::Marked,
            ) => SlotBackdrop::OpaqueTile,
        }
    }

    pub(super) fn styled_title(
        self,
        window_title: WindowTitle<'_>,
        tile_marking: WindowTileMarking,
    ) -> WindowTitle<'_> {
        match (self, self.slot_backdrop(tile_marking)) {
            (WindowSlotPresentation::Flat, _)
            | (WindowSlotPresentation::OutsideKeyedGroups, SlotBackdrop::Bare) => window_title,
            (WindowSlotPresentation::OutsideKeyedGroups, SlotBackdrop::OpaqueTile) => {
                window_title.color(primary_text_color)
            }
            (WindowSlotPresentation::InKeyedGroup, SlotBackdrop::Bare) => {
                window_title.without_group_key()
            }
            (WindowSlotPresentation::InKeyedGroup, SlotBackdrop::OpaqueTile) => {
                window_title.without_group_key().color(primary_text_color)
            }
        }
    }
}
