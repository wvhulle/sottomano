use iced::Element;

use super::{
    MenuBuilder, MenuEntry, MenuItem, MenuSubmenu, NestedMenuSurfaces,
    keyboard_handler::activated_by_keyboard,
    menu_builder::TrackedRow,
    menu_entries::{BesideRow, without_redundant_dividers},
    submenu_header::SubmenuContents,
};
use crate::{
    drag_reorder::ListEndCorners,
    popovers::{
        CascadeDirection, NestedMenuAction, NotchRowAnchor, NotchedPanel, NotchedPanelRegions,
        PublishedRegions, SatelliteRole,
        menu_row::{IconColumn, RowHoverReaction, SatelliteReach},
    },
    transitions::ExpansionState,
};

pub(super) enum OpenSubmenu<'view, SubmenuKey, Message> {
    Closed,
    Open {
        row_offset_px: f32,
        path: Vec<SubmenuKey>,
        entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    },
}

pub(super) enum SideCard<'view, Message> {
    Absent,
    Card {
        row_offset_px: f32,
        card: Element<'view, Message>,
    },
}

pub(super) struct BuiltPanel<'view, SubmenuKey, Message> {
    rows: Vec<Element<'view, Message>>,
    open_submenu: OpenSubmenu<'view, SubmenuKey, Message>,
    side_card: SideCard<'view, Message>,
}

impl<'view, SubmenuKey: Clone + PartialEq + 'view, Message: Clone + 'view, Publish>
    MenuBuilder<'view, SubmenuKey, Message, Publish>
where
    Publish: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone + 'view,
{
    pub(super) fn satellite_reach(
        &self,
        entries: &[MenuEntry<'view, SubmenuKey, Message>],
    ) -> SatelliteReach {
        let submenu_open = entries.iter().any(|entry| {
            matches!(
                entry,
                MenuEntry::Submenu(submenu)
                    if self.submenu_expansion(&submenu.key) == ExpansionState::Expanded
            )
        });
        if submenu_open {
            SatelliteReach::Open(self.chrome.orientation.direction)
        } else {
            SatelliteReach::Closed
        }
    }

    fn item_hover_reaction(
        &self,
        satellite_reach: SatelliteReach,
        ancestors: &[SubmenuKey],
    ) -> RowHoverReaction<Message> {
        match satellite_reach {
            SatelliteReach::Open(_) => RowHoverReaction::Reveals {
                reveal: (self.on_action)(NestedMenuAction::Opened(ancestors.to_vec())),
                satellite_reach,
                reveal_delay: self.chrome.style.reveal_delay,
            },
            SatelliteReach::Closed => RowHoverReaction::Highlights,
        }
    }

    pub(super) fn cascading_panel(
        &self,
        entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
        ancestors: &[SubmenuKey],
    ) -> BuiltPanel<'view, SubmenuKey, Message> {
        let entries = without_redundant_dividers(entries);
        let corners = ListEndCorners::new(entries.len(), self.chrome.style.frame_corners());
        let satellite_reach = self.satellite_reach(&entries);
        let item_hover_reaction = self.item_hover_reaction(satellite_reach, ancestors);
        let caret_column = match self.chrome.orientation.direction {
            CascadeDirection::Leftward
                if entries
                    .iter()
                    .any(|entry| matches!(entry, MenuEntry::Submenu(_))) =>
            {
                IconColumn::Reserved
            }
            CascadeDirection::Leftward | CascadeDirection::Rightward => IconColumn::Omitted,
        };
        let row_offsets: Vec<f32> = entries
            .iter()
            .scan(0.0, |next_offset_px, entry| {
                let row_offset_px = *next_offset_px;
                *next_offset_px += self.entry_height_px(entry);
                Some(row_offset_px)
            })
            .collect();
        entries.into_iter().zip(row_offsets).enumerate().fold(
            BuiltPanel {
                rows: Vec::new(),
                open_submenu: OpenSubmenu::Closed,
                side_card: SideCard::Absent,
            },
            |mut panel, (position, (entry, row_offset_px))| {
                let row_corners = corners.radius_at(position);
                let row = match entry {
                    MenuEntry::Divider => self.divider(),
                    MenuEntry::Item(MenuItem {
                        body,
                        emphasis,
                        beside,
                        wrapping,
                        ..
                    }) => {
                        if let BesideRow::Card(card) = beside {
                            panel.side_card = SideCard::Card {
                                row_offset_px,
                                card,
                            };
                        }
                        let leading = match caret_column {
                            IconColumn::Reserved => vec![self.blank_slot()],
                            IconColumn::Omitted => Vec::new(),
                        };
                        wrapping.applied(self.tracked_row(
                            TrackedRow {
                                body: activated_by_keyboard(body, emphasis),
                                emphasis,
                                leading,
                                trailing: Vec::new(),
                                hover_reaction: item_hover_reaction.clone(),
                            },
                            row_corners,
                        ))
                    }
                    MenuEntry::Submenu(submenu) => {
                        let submenu_contents = SubmenuContents::from(&submenu);
                        let MenuSubmenu {
                            key,
                            opening_row: header,
                            entries,
                            ..
                        } = submenu;
                        let path: Vec<SubmenuKey> =
                            ancestors.iter().cloned().chain([key.clone()]).collect();
                        let expansion_state = match submenu_contents {
                            SubmenuContents::Entries => self.submenu_expansion(&key),
                            SubmenuContents::Nothing => ExpansionState::Collapsed,
                        };
                        let row = self.tracked_row(
                            self.header_row(
                                header,
                                &path,
                                expansion_state,
                                satellite_reach,
                                submenu_contents,
                            ),
                            row_corners,
                        );
                        if expansion_state == ExpansionState::Expanded {
                            panel.open_submenu = OpenSubmenu::Open {
                                row_offset_px,
                                path,
                                entries,
                            };
                        }
                        row
                    }
                };
                panel.rows.push(row);
                panel
            },
        )
    }

    pub(super) fn submenu_panel(
        &self,
        entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
        path: &[SubmenuKey],
        anchor: NotchRowAnchor,
    ) -> NotchedPanel<'view, Message, Publish> {
        let depth = path.len();
        let BuiltPanel {
            rows,
            open_submenu,
            side_card,
        } = self.cascading_panel(entries, path);
        let scrolled_px = self.state.scrolled_px(depth);
        let list = self.scrolled_list(rows, depth);
        let nested_panels = match open_submenu {
            OpenSubmenu::Closed => Vec::new(),
            OpenSubmenu::Open {
                row_offset_px,
                path,
                entries,
            } => vec![self.submenu_panel(
                entries,
                &path,
                NotchRowAnchor::WithinParent {
                    row_offset: row_offset_px - scrolled_px,
                },
            )],
        };
        let card_panels = match side_card {
            SideCard::Absent => Vec::new(),
            SideCard::Card {
                row_offset_px,
                card,
            } => vec![self.panel(
                SatelliteRole::SideCard,
                card,
                NotchRowAnchor::WithinParent {
                    row_offset: row_offset_px - scrolled_px,
                },
            )],
        };
        self.panel(SatelliteRole::Submenu, list, anchor)
            .beside(nested_panels.into_iter().chain(card_panels))
    }

    pub(super) fn cascading_surfaces(
        &self,
        entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    ) -> NestedMenuSurfaces<'view, Message> {
        let BuiltPanel {
            rows,
            open_submenu,
            side_card,
        } = self.cascading_panel(entries, &[]);
        let scrolled_px = self.state.scrolled_px(0);
        let primary = self.scrolled_list(rows, 0);
        let submenu_satellites = match open_submenu {
            OpenSubmenu::Closed => Vec::new(),
            OpenSubmenu::Open {
                row_offset_px,
                path,
                entries,
            } => vec![
                self.submenu_panel(
                    entries,
                    &path,
                    NotchRowAnchor::FromPrimaryTop(row_offset_px - scrolled_px),
                )
                .into(),
            ],
        };
        NestedMenuSurfaces {
            primary,
            satellites: submenu_satellites
                .into_iter()
                .chain(self.primary_side_card(side_card, scrolled_px))
                .collect(),
        }
    }

    pub(super) fn primary_side_card(
        &self,
        side_card: SideCard<'view, Message>,
        scrolled_px: f32,
    ) -> Vec<Element<'view, Message>> {
        match side_card {
            SideCard::Absent => Vec::new(),
            SideCard::Card {
                row_offset_px,
                card,
            } => vec![
                self.panel(
                    SatelliteRole::SideCard,
                    card,
                    NotchRowAnchor::FromPrimaryTop(row_offset_px - scrolled_px),
                )
                .into(),
            ],
        }
    }
}
