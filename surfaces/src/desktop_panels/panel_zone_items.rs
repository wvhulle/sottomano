use iced::{Element, Length, alignment::Vertical, widget::container};

use crate::desktop_panels::panel_frame::{PanelGroupFrame, panel_frame};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedGroup {
    At(usize),
    Absent,
}

pub enum PanelZoneItem<'view, Message> {
    Group(Element<'view, Message>),
    TiledGroup(Element<'view, Message>),
    Ungrouped(Element<'view, Message>),
    FramedZone(Element<'view, Message>),
}

impl<'view, Message: 'view> PanelZoneItem<'view, Message> {
    #[must_use]
    pub fn map<Mapped: 'view>(
        self,
        mapping: impl Fn(Message) -> Mapped + 'view,
    ) -> PanelZoneItem<'view, Mapped> {
        match self {
            PanelZoneItem::Group(content) => PanelZoneItem::Group(content.map(mapping)),
            PanelZoneItem::TiledGroup(content) => PanelZoneItem::TiledGroup(content.map(mapping)),
            PanelZoneItem::Ungrouped(content) => PanelZoneItem::Ungrouped(content.map(mapping)),
            PanelZoneItem::FramedZone(content) => PanelZoneItem::FramedZone(content.map(mapping)),
        }
    }

    #[must_use]
    pub fn unframed(self) -> Element<'view, Message> {
        match self {
            PanelZoneItem::Group(content)
            | PanelZoneItem::TiledGroup(content)
            | PanelZoneItem::Ungrouped(content)
            | PanelZoneItem::FramedZone(content) => content,
        }
    }

    #[must_use]
    pub fn framed(self, group_frame: &PanelGroupFrame) -> Element<'view, Message> {
        let styled_frame = |content: Element<'view, Message>| -> Element<'view, Message> {
            panel_frame(content, group_frame.frame, group_frame.outline_width_px)
                .outlined_sides(group_frame.outlined_sides)
                .backdrop_blur(group_frame.backdrop_blur)
                .into()
        };
        let panel_height = Length::Fixed(group_frame.height_px);
        match self {
            PanelZoneItem::Group(content) => styled_frame(
                container(content)
                    .padding([0.0, group_frame.horizontal_padding_px])
                    .height(panel_height)
                    .align_y(Vertical::Center)
                    .into(),
            ),
            PanelZoneItem::TiledGroup(content) => styled_frame(
                container(content)
                    .padding(group_frame.marker_thickness_px)
                    .height(panel_height)
                    .align_y(Vertical::Center)
                    .into(),
            ),
            PanelZoneItem::Ungrouped(content) => container(styled_frame(content))
                .padding([group_frame.marker_thickness_px, 0.0])
                .height(panel_height)
                .align_y(Vertical::Center)
                .into(),
            PanelZoneItem::FramedZone(content) => content,
        }
    }
}

pub struct PanelGroupViews<'view, Message> {
    pub groups: Vec<PanelZoneItem<'view, Message>>,
    pub focused_group: FocusedGroup,
}

impl<'view, Message> From<Vec<Element<'view, Message>>> for PanelGroupViews<'view, Message> {
    fn from(groups: Vec<Element<'view, Message>>) -> Self {
        Self {
            groups: groups.into_iter().map(PanelZoneItem::Group).collect(),
            focused_group: FocusedGroup::Absent,
        }
    }
}

impl<'view, Message: 'view> PanelGroupViews<'view, Message> {
    #[must_use]
    pub fn map<Mapped: 'view>(
        self,
        mapping: impl Fn(Message) -> Mapped + Clone + 'view,
    ) -> PanelGroupViews<'view, Mapped> {
        PanelGroupViews {
            groups: self
                .groups
                .into_iter()
                .map(|group| group.map(mapping.clone()))
                .collect(),
            focused_group: self.focused_group,
        }
    }
}

impl<'view, Message> FromIterator<PanelGroupViews<'view, Message>>
    for PanelGroupViews<'view, Message>
{
    fn from_iter<Views: IntoIterator<Item = PanelGroupViews<'view, Message>>>(
        group_views: Views,
    ) -> Self {
        group_views.into_iter().fold(
            Self {
                groups: Vec::new(),
                focused_group: FocusedGroup::Absent,
            },
            |mut combined, appended| {
                let offset = combined.groups.len();
                combined.focused_group = match (combined.focused_group, appended.focused_group) {
                    (FocusedGroup::At(position), _) => FocusedGroup::At(position),
                    (FocusedGroup::Absent, FocusedGroup::At(position)) => {
                        FocusedGroup::At(offset + position)
                    }
                    (FocusedGroup::Absent, FocusedGroup::Absent) => FocusedGroup::Absent,
                };
                combined.groups.extend(appended.groups);
                combined
            },
        )
    }
}
