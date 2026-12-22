use iced::advanced::text::LineHeight;
mod attached_panel;
mod card_figure_views;
mod pinned_breadcrumb;
mod section_badge_rows;

use std::iter::once;

use corredo::{
    changing_text::{TextPresence, TransitionStyle, TransitioningText},
    orientation::Axis,
    selection_scroll::{ScrollEdgeFade, WheelAxes},
    theming::{FrameStyle, secondary_text_color},
    width_layout::equal_width_column,
};
use iced::{
    Color, Element, Length, Padding, Pixels,
    alignment::Vertical,
    border::Radius,
    widget::{Column, Space, Text, container, row, text, text::Wrapping},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use self::attached_panel::SunkenJoin;
use crate::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        PinnedBreadcrumb, PopupMessage, PressAction,
        hover_card_body::{
            Caption, Section, SectionBadge, SectionContent, shown_hover_card::HoverCard,
        },
        value_cells::wrapped_text,
    },
    icon_catalog::window_icons::WindowAssets,
    shell_theme::{
        configured_scroll::configured_scroll,
        menu_row_metrics::menu_metrics,
        themed_text::{
            hover_card_text_effects, panel_text, resolved_font_faces, resolved_text_face,
        },
    },
};

const VALUE_COLUMN_WIDTH_PX: f32 = 620.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardBlockOrder {
    TitleOnTop,
    GesturesOnTop,
}

#[derive(Clone, Copy)]
pub struct HoverCardContent<'card> {
    hover_card: &'card HoverCard,
    config: &'card Config,
    assets: WindowAssets<'card>,
    clock: Clock,
    presence: TextPresence,
    block_order: CardBlockOrder,
}

impl<'card> HoverCardContent<'card> {
    #[must_use]
    pub fn new(
        hover_card: &'card HoverCard,
        config: &'card Config,
        assets: WindowAssets<'card>,
        clock: Clock,
    ) -> Self {
        Self {
            hover_card,
            config,
            assets,
            clock,
            presence: TextPresence::Shown,
            block_order: CardBlockOrder::TitleOnTop,
        }
    }

    #[must_use]
    pub fn opened_from(self, panel_position: Position) -> Self {
        let block_order = match panel_position {
            Position::Top => CardBlockOrder::GesturesOnTop,
            Position::Bottom | Position::Left => CardBlockOrder::TitleOnTop,
        };
        Self {
            block_order,
            ..self
        }
    }

    fn in_badge_state(self, badge: SectionBadge) -> Self {
        let presence = match badge {
            SectionBadge::Loading => TextPresence::Placeholder,
            SectionBadge::Poll { .. }
            | SectionBadge::Push
            | SectionBadge::PushPoll { .. }
            | SectionBadge::ReadOnce
            | SectionBadge::Expected
            | SectionBadge::Unread
            | SectionBadge::Failed => TextPresence::Shown,
            SectionBadge::Shell => return self,
        };
        Self { presence, ..self }
    }

    fn transition(&self, presence: TextPresence) -> TransitionStyle {
        TransitionStyle {
            effects: hover_card_text_effects(self.config.hover_cards.loading),
            presence,
            highlight: Color::from(self.config.theme.palette.highlight.components),
        }
    }

    #[must_use]
    pub fn view(self, frame: FrameStyle) -> Element<'static, PopupMessage> {
        self.stacked_blocks(Vec::new(), frame)
    }

    #[must_use]
    pub fn pinned_view(
        self,
        breadcrumb: &PinnedBreadcrumb,
        frame: FrameStyle,
    ) -> Element<'static, PopupMessage> {
        let card = self.hover_card;
        let square_corners = Radius::from(0.0);
        let title_corners = if card.sections.is_empty()
            && card.gestures.is_empty()
            && card.keybinds.is_empty()
            && card.alerts.is_empty()
        {
            frame.corner_radius()
        } else {
            match self.block_order {
                CardBlockOrder::TitleOnTop => square_corners.top(frame.corner_radius_px),
                CardBlockOrder::GesturesOnTop => square_corners.bottom(frame.corner_radius_px),
            }
        };
        self.stacked_blocks(
            vec![self.breadcrumb_block(breadcrumb, frame, title_corners)],
            frame,
        )
    }

    fn stacked_blocks(
        self,
        title_strip: Vec<Element<'static, PopupMessage>>,
        frame: FrameStyle,
    ) -> Element<'static, PopupMessage> {
        let card = self.hover_card;
        let sections_block =
            (!card.sections.is_empty()).then(|| self.sections_block(&card.sections, frame));
        let title_then_sections: Vec<Element<'static, PopupMessage>> =
            title_strip.into_iter().chain(sections_block).collect();
        let blocks_in_order: Vec<Element<'static, PopupMessage>> = match self.block_order {
            CardBlockOrder::TitleOnTop => title_then_sections,
            CardBlockOrder::GesturesOnTop => title_then_sections.into_iter().rev().collect(),
        };
        let framed_blocks: Vec<Element<'static, PopupMessage>> = blocks_in_order
            .into_iter()
            .enumerate()
            .flat_map(|(position, block)| {
                (position > 0)
                    .then(|| self.recessed_edge())
                    .into_iter()
                    .chain(once(block))
            })
            .collect();
        if card.gestures.is_empty() && card.keybinds.is_empty() && card.alerts.is_empty() {
            return equal_width_column(framed_blocks).into();
        }
        if framed_blocks.is_empty() {
            return self.sunken_stack(SunkenJoin::Alone, frame);
        }
        let framed_column = equal_width_column(framed_blocks);
        match self.block_order {
            CardBlockOrder::TitleOnTop => equal_width_column([
                framed_column.into(),
                self.sunken_stack(SunkenJoin::BelowContent, frame),
            ]),
            CardBlockOrder::GesturesOnTop => equal_width_column([
                self.sunken_stack(SunkenJoin::AboveContent, frame),
                framed_column.into(),
            ]),
        }
        .into()
    }

    fn sections_block(
        &self,
        sections: &[Section],
        frame: FrameStyle,
    ) -> Element<'static, PopupMessage> {
        let section_views = sections.iter().map(|section| self.section(section, frame));
        configured_scroll(
            container(
                equal_width_column(section_views)
                    .spacing(self.config.theme.spacing.group_gap)
                    .width(Length::Fill),
            )
            .padding(self.shell_padding()),
            Axis::Vertical,
            self.config,
        )
        .edge_fade(ScrollEdgeFade::within_frame(
            frame,
            self.config.theme.line_widths.outlines_and_dividers,
            self.scroll_fade_extent_px(),
        ))
        .into()
    }

    fn scroll_fade_extent_px(&self) -> f32 {
        self.config.group_menus.scroll_fade_rows * menu_metrics(self.config).row_height_px
    }

    #[must_use]
    pub fn press_actions_table(&self, actions: &[PressAction]) -> Element<'static, PopupMessage> {
        let font = &self.config.theme.font;
        Column::with_children(actions.iter().map(|action| {
            row([
                container(
                    IconGlyph::from(action.gesture)
                        .view(font.small_text_size_px, secondary_text_color),
                )
                .width(font.icon_size_px)
                .into(),
                self.small_dim_text(action.does.clone().into_owned()).into(),
            ])
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Vertical::Center)
            .into()
        }))
        .spacing(self.config.theme.spacing.item_gap)
        .into()
    }

    pub fn loading_placeholder(&self) -> Element<'static, PopupMessage> {
        let font = &self.config.theme.font;
        let line_height_px = LineHeight::default()
            .to_absolute(Pixels(font.text_size_px))
            .0;
        TransitioningText::new(
            container(Space::new())
                .width(VALUE_COLUMN_WIDTH_PX)
                .height(line_height_px),
            String::new(),
            self.transition(TextPresence::Placeholder),
            resolved_text_face(font),
            secondary_text_color,
        )
        .into()
    }

    fn content_inset(&self) -> Padding {
        let inset = self.config.theme.spacing.surface_inset;
        Padding::ZERO.horizontal(inset)
    }

    fn shell_padding(&self) -> Padding {
        let inset = self.config.theme.spacing.surface_inset;
        Padding::ZERO.vertical(inset)
    }

    fn title_padding(&self) -> Padding {
        Padding::ZERO.left(self.config.theme.spacing.item_gap)
    }

    fn inset(&self, content: Element<'static, PopupMessage>) -> Element<'static, PopupMessage> {
        container(content).padding(self.content_inset()).into()
    }

    fn small_text(&self, text: String) -> Text<'static> {
        panel_text(&self.config.theme.font, text).size(self.config.theme.font.small_text_size_px)
    }

    fn small_dim_text(&self, text: String) -> Text<'static> {
        self.small_text(text).style(text::secondary)
    }

    fn section(&self, section: &Section, frame: FrameStyle) -> Element<'static, PopupMessage> {
        let delivered = self.in_badge_state(section.badge);
        let section_view = match &section.body.content {
            SectionContent::Table(table) => table.view(&delivered.record_table_style()),
            SectionContent::WideTable(table) => configured_scroll(
                table.view(&delivered.record_table_style()),
                Axis::Horizontal,
                self.config,
            )
            .wheel_axes(WheelAxes::AlongOnly)
            .edge_fade(ScrollEdgeFade::away_from_frame(
                frame,
                self.scroll_fade_extent_px(),
            ))
            .into(),
            SectionContent::Paragraph(text) => delivered.paragraph(text.clone()),
            SectionContent::Drawn(widget) => (widget.draw)(&delivered),
        };
        self.inset(
            equal_width_column(
                once(self.heading_row(section.title, section.badge))
                    .chain(self.caption_rows(&section.body.caption))
                    .chain(once(section_view)),
            )
            .spacing(self.config.theme.spacing.item_gap)
            .width(Length::Fill)
            .into(),
        )
    }

    fn heading_row(&self, title: &str, badge: SectionBadge) -> Element<'static, PopupMessage> {
        let font = &self.config.theme.font;
        let bold_title = panel_text(font, title.to_owned())
            .font(resolved_font_faces(font).bold)
            .style(text::base);
        row([
            container(bold_title)
                .padding(self.title_padding())
                .width(Length::Fill)
                .into(),
            self.badge_view(badge),
        ])
        .spacing(self.config.theme.spacing.group_gap)
        .align_y(Vertical::Bottom)
        .into()
    }

    fn caption_rows(&self, caption: &Caption) -> Vec<Element<'static, PopupMessage>> {
        match caption {
            Caption::Uncaptioned => Vec::new(),
            Caption::Captioned(caption) => vec![
                container(self.small_dim_text(caption.clone()))
                    .max_width(VALUE_COLUMN_WIDTH_PX)
                    .padding(self.title_padding())
                    .into(),
            ],
        }
    }

    pub fn paragraph(&self, text: String) -> Element<'static, PopupMessage> {
        wrapped_text(
            &self.config.theme.font,
            text,
            secondary_text_color,
            VALUE_COLUMN_WIDTH_PX,
            Wrapping::default(),
        )
        .into()
    }
}
