use iced::{
    Border, Element, Length, Theme,
    border::Radius,
    widget::{container, rule, stack},
};

use super::{
    MenuBuilder, MenuEntry, MenuItem, MenuSubmenu, NestedMenuSurfaces,
    cascading_panels::SideCard,
    menu_entries::{BesideRow, shared_icon_column, without_redundant_dividers},
    submenu_header::SubmenuContents,
};
use crate::{
    drag_reorder::ListEndCorners,
    popovers::{
        MenuRowContent, NotchedPanelRegions, PublishedRegions,
        menu_row::{IconColumn, IconSide, SatelliteReach},
    },
    theming::{background_strong_color, background_weak_color},
    transitions::ExpansionState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SectionDivider {
    Above,
    Absent,
}

pub(super) enum AccordionLine<'view, SubmenuKey, Message> {
    Item {
        item: MenuItem<'view, Message>,
        depth: usize,
    },
    Divider {
        depth: usize,
    },
    Header {
        header: MenuRowContent<'view, Message>,
        path: Vec<SubmenuKey>,
        expansion_state: ExpansionState,
        section_divider: SectionDivider,
        submenu_contents: SubmenuContents,
    },
}

impl<'view, SubmenuKey: Clone + PartialEq + 'view, Message: Clone + 'view, Publish>
    MenuBuilder<'view, SubmenuKey, Message, Publish>
where
    Publish: Fn(&NotchedPanelRegions) -> PublishedRegions + Clone + 'view,
{
    pub(super) fn accordion_lines(
        &self,
        entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
        ancestors: &[SubmenuKey],
    ) -> Vec<AccordionLine<'view, SubmenuKey, Message>> {
        let depth = ancestors.len();
        let entries = without_redundant_dividers(entries);
        let section_dividers: Vec<SectionDivider> = [SectionDivider::Absent]
            .into_iter()
            .chain(entries.iter().map(|entry| match (depth, entry) {
                (0, MenuEntry::Submenu(_)) => SectionDivider::Above,
                _ => SectionDivider::Absent,
            }))
            .collect();
        entries
            .into_iter()
            .zip(section_dividers)
            .flat_map(|(entry, section_divider)| match entry {
                MenuEntry::Item(item) => vec![AccordionLine::Item { item, depth }],
                MenuEntry::Divider => vec![AccordionLine::Divider { depth }],
                MenuEntry::Submenu(MenuSubmenu {
                    key,
                    header,
                    entries,
                }) => {
                    let path: Vec<SubmenuKey> =
                        ancestors.iter().cloned().chain([key.clone()]).collect();
                    let expansion_state = self.submenu_expansion(&key);
                    let submenu_contents = SubmenuContents::from(entries.as_slice());
                    let shown_lines = match expansion_state {
                        ExpansionState::Expanded => self.accordion_lines(entries, &path),
                        ExpansionState::Collapsed => Vec::new(),
                    };
                    [AccordionLine::Header {
                        header,
                        path,
                        expansion_state,
                        section_divider,
                        submenu_contents,
                    }]
                    .into_iter()
                    .chain(shown_lines)
                    .collect()
                }
            })
            .collect()
    }

    pub(super) fn accordion_line_height_px(
        &self,
        line: &AccordionLine<'view, SubmenuKey, Message>,
    ) -> f32 {
        match line {
            AccordionLine::Divider { .. } => self.divider_height_px(),
            AccordionLine::Item { .. } | AccordionLine::Header { .. } => {
                self.chrome.metrics.row_height_px
            }
        }
    }

    pub(super) fn accordion_surfaces(
        &self,
        entries: Vec<MenuEntry<'view, SubmenuKey, Message>>,
    ) -> NestedMenuSurfaces<'view, Message> {
        let lines = self.accordion_lines(entries, &[]);
        let icon_column = shared_icon_column(lines.iter().filter_map(|line| match line {
            AccordionLine::Item { item, .. } => Some(&item.row.content),
            AccordionLine::Header { header, .. } => Some(header),
            AccordionLine::Divider { .. } => None,
        }));
        let corners = ListEndCorners::new(lines.len(), self.chrome.style.frame_corners());
        let row_offsets: Vec<f32> = lines
            .iter()
            .scan(0.0, |next_offset_px, line| {
                let row_offset_px = *next_offset_px;
                *next_offset_px += self.accordion_line_height_px(line);
                Some(row_offset_px)
            })
            .collect();
        let mut side_card = SideCard::Absent;
        let rows = lines
            .into_iter()
            .zip(row_offsets)
            .enumerate()
            .map(|(position, (line, row_offset_px))| {
                let row_corners = corners.radius_at(position);
                match line {
                    AccordionLine::Divider { depth } => section_row(
                        self.divider(),
                        section_backing(depth),
                        row_corners,
                        SectionDivider::Absent,
                        self.chrome.metrics.outline_width_px,
                    ),
                    AccordionLine::Item {
                        item:
                            MenuItem {
                                mut row,
                                beside,
                                wrapping,
                            },
                        depth,
                    } => {
                        if let BesideRow::Card(card) = beside {
                            side_card = SideCard::Card {
                                row_offset_px,
                                card,
                            };
                        }
                        row.content =
                            row.content
                                .within(icon_column, IconColumn::Omitted, IconSide::Leading);
                        row.content.indent_levels = depth;
                        section_row(
                            wrapping.applied(self.tracked_row(row, row_corners, &[], position)),
                            section_backing(depth),
                            row_corners,
                            SectionDivider::Absent,
                            self.chrome.metrics.outline_width_px,
                        )
                    }
                    AccordionLine::Header {
                        mut header,
                        path,
                        expansion_state,
                        section_divider,
                        submenu_contents,
                    } => {
                        let depth = path.len() - 1;
                        header = header.within(icon_column, IconColumn::Omitted, IconSide::Leading);
                        header.indent_levels = depth;
                        let backing = match expansion_state {
                            ExpansionState::Expanded => ExpansionState::Expanded,
                            ExpansionState::Collapsed => section_backing(depth),
                        };
                        section_row(
                            self.tracked_row(
                                self.header_row(
                                    header,
                                    &path,
                                    expansion_state,
                                    SatelliteReach::Closed,
                                    submenu_contents,
                                ),
                                row_corners,
                                &[],
                                position,
                            ),
                            backing,
                            row_corners,
                            section_divider,
                            self.chrome.metrics.outline_width_px,
                        )
                    }
                }
            })
            .collect();
        let scrolled_px = self.state.scrolled_px(0);
        NestedMenuSurfaces {
            primary: self.scrolled_list(rows, 0),
            satellites: self.primary_side_card(side_card, scrolled_px),
        }
    }
}

fn section_backing(depth: usize) -> ExpansionState {
    match depth {
        0 => ExpansionState::Collapsed,
        _ => ExpansionState::Expanded,
    }
}

fn section_row<'view, Message: 'view>(
    row: Element<'view, Message>,
    backing: ExpansionState,
    row_corners: Radius,
    divider: SectionDivider,
    divider_width: f32,
) -> Element<'view, Message> {
    let backed = container(row)
        .width(Length::Fill)
        .style(move |theme: &Theme| container::Style {
            background: match backing {
                ExpansionState::Expanded => Some(background_weak_color(theme).into()),
                ExpansionState::Collapsed => None,
            },
            border: Border {
                radius: row_corners,
                ..Border::default()
            },
            ..container::Style::default()
        });
    match divider {
        SectionDivider::Above => stack![
            backed,
            container(
                rule::horizontal(divider_width).style(|theme: &Theme| rule::Style {
                    color: background_strong_color(theme),
                    radius: Radius::default(),
                    fill_mode: rule::FillMode::Full,
                    snap: true,
                })
            )
            .align_top(Length::Fill)
        ]
        .into(),
        SectionDivider::Absent => backed.into(),
    }
}
