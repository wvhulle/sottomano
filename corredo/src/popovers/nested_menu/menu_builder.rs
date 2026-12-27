use std::rc::Rc;

use iced::{
    Element,
    border::Radius,
    widget::{Space, container},
};

use super::{ActionReport, CaretGlyph, MenuChrome, MenuEntry};
use crate::{
    gauges::activity_line,
    orientation::Axis,
    popovers::{
        MenuRowEmphasis, NestedMenuAction, NestedMenuPresentation, NestedMenuState, NotchRowAnchor,
        NotchedPanel, NotchedPanelRegions, PublishedRegions, SatelliteRole,
        menu_row::{MenuRowLook, RowFrame, RowHoverReaction, framed_menu_row},
        notched_panel,
    },
    selection_scroll::{ScrollEdgeFade, selection_following_scroll},
    theming::background_weak_color,
    transitions::ExpansionState,
    width_layout::equal_width_column,
};

pub(super) struct TrackedRow<'view, Message> {
    pub(super) body: Element<'view, Message>,
    pub(super) emphasis: MenuRowEmphasis,
    pub(super) leading: Vec<Element<'view, Message>>,
    pub(super) trailing: Vec<Element<'view, Message>>,
    pub(super) hover_reaction: RowHoverReaction<Message>,
}

pub(super) struct MenuBuilder<'view, SubmenuKey, Message, Publish> {
    pub(super) state: NestedMenuState<SubmenuKey>,
    pub(super) presentation: NestedMenuPresentation,
    pub(super) on_action: ActionReport<'view, SubmenuKey, Message>,
    pub(super) caret: CaretGlyph<'view, Message>,
    pub(super) chrome: MenuChrome,
    pub(super) publish: Publish,
}

impl<'view, SubmenuKey: Clone + PartialEq + 'view, Message: Clone + 'view, Publish>
    MenuBuilder<'view, SubmenuKey, Message, Publish>
where
    Publish: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone + 'view,
{
    pub(super) fn submenu_expansion(&self, key: &SubmenuKey) -> ExpansionState {
        if self.state.open_submenus.contains(key) {
            ExpansionState::Expanded
        } else {
            ExpansionState::Collapsed
        }
    }

    pub(super) fn tracked_row(&self, row: TrackedRow<'view, Message>) -> Element<'view, Message> {
        let TrackedRow {
            body,
            emphasis,
            leading,
            trailing,
            hover_reaction,
        } = row;
        framed_menu_row(
            body,
            RowFrame {
                leading,
                trailing,
                look: MenuRowLook {
                    emphasis,
                    highlight_corners: Radius::from(
                        (self.chrome.style.submenu_frame.corner_radius_px
                            - self.chrome.metrics.highlight_inset_px)
                            .max(0.0),
                    ),
                    highlight_inset_px: self.chrome.metrics.highlight_inset_px,
                },
                hover_reaction,
            },
            self.chrome.metrics,
        )
    }

    pub(super) fn blank_slot(&self) -> Element<'view, Message> {
        Space::new().width(self.chrome.metrics.icon_slot_px).into()
    }

    pub(super) fn indent(&self, depth: usize) -> Vec<Element<'view, Message>> {
        (0..depth)
            .map(|_| {
                Space::new()
                    .width(self.chrome.metrics.indent_step_px)
                    .into()
            })
            .collect()
    }

    pub(super) fn divider_height_px(&self) -> f32 {
        self.chrome.metrics.item_spacing_px + self.chrome.metrics.outline_width_px
    }

    pub(super) fn entry_height_px(&self, entry: &MenuEntry<'view, SubmenuKey, Message>) -> f32 {
        match entry {
            MenuEntry::Divider => self.divider_height_px(),
            MenuEntry::Item(_) | MenuEntry::Submenu(_) => self.chrome.metrics.row_height_px,
        }
    }

    pub(super) fn divider(&self) -> Element<'view, Message> {
        container(activity_line(
            Axis::Horizontal,
            background_weak_color,
            1.0,
            self.chrome.metrics.outline_width_px,
        ))
        .center_y(self.divider_height_px())
        .into()
    }

    pub(super) fn scrolled_list(
        &self,
        rows: Vec<Element<'view, Message>>,
        depth: usize,
    ) -> Element<'view, Message> {
        let on_action = Rc::clone(&self.on_action);
        selection_following_scroll(
            equal_width_column(rows),
            Axis::Vertical,
            self.chrome.wheel_line_px,
        )
        .paced(self.chrome.pacing)
        .kinetic_glide(self.chrome.glide_decay)
        .edge_fade(ScrollEdgeFade::within_frame(
            self.chrome.style.submenu_frame,
            self.chrome.metrics.outline_width_px,
            self.chrome.style.fade_extent_px,
        ))
        .controlled(self.state.scrolled_px(depth), move |scrolled_px| {
            on_action(NestedMenuAction::Scrolled { depth, scrolled_px })
        })
        .into()
    }

    pub(super) fn panel(
        &self,
        role: SatelliteRole,
        content: Element<'view, Message>,
        row: NotchRowAnchor,
    ) -> NotchedPanel<'view, Message, Publish> {
        let frame = match role {
            SatelliteRole::Submenu => self.chrome.style.submenu_frame,
            SatelliteRole::SideCard => self.chrome.style.side_card_frame,
        };
        notched_panel(content, self.chrome.orientation, row)
            .publishes_regions(self.publish.clone())
            .role(role)
            .frame(frame, self.chrome.metrics.outline_width_px)
            .row_height(self.chrome.metrics.row_height_px)
            .gap_to_parent(self.chrome.style.gap_to_parent_px)
            .submenu_connector(self.chrome.style.submenu_connector)
            .morph(self.chrome.style.morph)
    }
}
