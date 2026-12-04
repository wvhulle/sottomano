use std::ops::Range;

use iced::border::Radius;

use super::{UngroupedSlotLook, travelling_highlight::HighlightMark};
use crate::{
    drag_reorder::{ListEndCorners, slot_group::SlotTileInset},
    orientation::Edge,
};

pub(super) struct GroupedSlots {
    pub(super) positions: Range<usize>,
    pub(super) tile_inset: SlotTileInset,
}

pub(super) struct SlotMarking<'groups> {
    pub(super) grouped_slots: &'groups [GroupedSlots],
    pub(super) ungrouped_look: &'groups UngroupedSlotLook<'groups>,
}

impl SlotMarking<'_> {
    fn grouped_slots_at(&self, slot_position: usize) -> Option<&GroupedSlots> {
        self.grouped_slots
            .iter()
            .find(|grouped| grouped.positions.contains(&slot_position))
    }

    pub(super) fn tile_inset_at(&self, slot_position: usize) -> Option<SlotTileInset> {
        match self.grouped_slots_at(slot_position) {
            Some(grouped) => Some(grouped.tile_inset),
            None => self.ungrouped_look.tile_inset(),
        }
    }

    pub(super) fn ungrouped_positions(&self, slot_count: usize) -> Vec<usize> {
        (0..slot_count)
            .filter(|slot_position| self.grouped_slots_at(*slot_position).is_none())
            .collect()
    }

    pub(super) fn slot_marks(
        &self,
        slot_count: usize,
        edge: Edge,
        frame_corners: Radius,
        thickness: f32,
    ) -> Vec<HighlightMark> {
        let end_corners = ListEndCorners::new(slot_count, frame_corners);
        (0..slot_count)
            .map(|slot_position| match self.tile_inset_at(slot_position) {
                Some(tile_inset) => HighlightMark::Tile { tile_inset },
                None => HighlightMark::EdgeBand {
                    edge,
                    corners: end_corners.radius_at(slot_position),
                    thickness,
                },
            })
            .collect()
    }
}
