use std::convert::identity;

use corredo::popovers::NestedMenuOpenTrigger;
use iced::{
    Alignment, Element, Length, Padding,
    alignment::Vertical,
    widget::{Row, Space, Stack, container},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::hover_cards::{HoverCardMessage, HoverTarget, hoverable};

pub fn dragged_slot_content<'view, Message: 'view>(
    content: impl Into<Element<'view, Message>>,
    config: &Config,
) -> Element<'view, Message> {
    container(content)
        .padding([0.0, config.theme.spacing.item_gap])
        .center_y(config.desktop_panels.height)
        .into()
}

pub struct PanelSlot<'view, Message> {
    content: Element<'view, Message>,
    indicator: Element<'view, Message>,
    ticks: SlotTicks<'view, Message>,
    along_panel_padding: f32,
    marker_thickness: f32,
}

enum SlotTicks<'view, Message> {
    Unticked,
    Ticked(Element<'view, Message>),
}

impl<'view, Message: 'view> PanelSlot<'view, Message> {
    #[must_use]
    pub fn new(
        content: Element<'view, Message>,
        indicator: Element<'view, Message>,
        marker_thickness: f32,
    ) -> Self {
        Self {
            content,
            indicator,
            ticks: SlotTicks::Unticked,
            along_panel_padding: 0.0,
            marker_thickness,
        }
    }

    #[must_use]
    pub fn ticks(mut self, ticks: Element<'view, Message>) -> Self {
        self.ticks = SlotTicks::Ticked(ticks);
        self
    }

    #[must_use]
    pub fn padded_along_panel(mut self, along_panel_padding: f32) -> Self {
        self.along_panel_padding = along_panel_padding;
        self
    }

    #[must_use]
    pub fn view(self, position: Position) -> Element<'view, Message> {
        self.arranged(position, identity)
    }

    #[must_use]
    pub fn hovered(
        self,
        position: Position,
        opening: NestedMenuOpenTrigger,
        target: HoverTarget,
        wrap: impl Fn(HoverCardMessage) -> Message + 'view,
    ) -> Element<'view, Message> {
        self.arranged(position, |label_with_edge_line| {
            hoverable(opening, label_with_edge_line, target, wrap)
        })
    }

    fn arranged(
        self,
        position: Position,
        wrap_target: impl FnOnce(Element<'view, Message>) -> Element<'view, Message>,
    ) -> Element<'view, Message> {
        let Self {
            content,
            indicator,
            ticks,
            along_panel_padding,
            marker_thickness: band,
        } = self;
        match position {
            Position::Bottom => layered([
                wrap_target(layered([
                    label_across_bar(content, along_panel_padding),
                    pinned_to_edge(indicator, Vertical::Top),
                ])),
                pinned_to_edge(
                    ticks_across(ticks, band, Vertical::Bottom),
                    Vertical::Bottom,
                ),
            ]),
            Position::Top => layered([
                wrap_target(layered([
                    label_across_bar(content, along_panel_padding),
                    pinned_to_edge(indicator, Vertical::Bottom),
                ])),
                pinned_to_edge(ticks_across(ticks, band, Vertical::Top), Vertical::Top),
            ]),
            Position::Left => Row::with_children([
                match ticks {
                    SlotTicks::Ticked(ticks) => ticks,
                    SlotTicks::Unticked => Space::new().width(band).into(),
                },
                wrap_target(
                    Row::with_children([
                        container(content)
                            .padding(Padding::ZERO.vertical(along_panel_padding))
                            .into(),
                        indicator,
                    ])
                    .align_y(Alignment::Center)
                    .into(),
                ),
            ])
            .align_y(Alignment::Center)
            .into(),
        }
    }
}

fn layered<'view, Message: 'view, const LAYER_COUNT: usize>(
    layers: [Element<'view, Message>; LAYER_COUNT],
) -> Element<'view, Message> {
    Stack::with_children(layers)
        .width(Length::Shrink)
        .height(Length::Fill)
        .into()
}

fn pinned_to_edge<'view, Message: 'view>(
    band: Element<'view, Message>,
    edge: Vertical,
) -> Element<'view, Message> {
    container(band).height(Length::Fill).align_y(edge).into()
}

fn label_across_bar<'view, Message: 'view>(
    content: Element<'view, Message>,
    along_panel_padding: f32,
) -> Element<'view, Message> {
    container(content)
        .padding(Padding::ZERO.horizontal(along_panel_padding))
        .height(Length::Fill)
        .align_y(Vertical::Center)
        .into()
}

fn ticks_across<'view, Message: 'view>(
    ticks: SlotTicks<'view, Message>,
    band: f32,
    edge: Vertical,
) -> Element<'view, Message> {
    match ticks {
        SlotTicks::Ticked(ticks) => container(ticks).height(band).align_y(edge).into(),
        SlotTicks::Unticked => Space::new().height(band).into(),
    }
}
