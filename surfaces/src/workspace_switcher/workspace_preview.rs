use std::iter;

use corredo::theming::{
    background_color, background_strong_color, background_weak_color, danger_color, primary_color,
    secondary_text_color, text_color, thin_outline,
};
use iced::{
    Color, ContentFit, Element, Length, Padding, Shadow, Theme, Vector,
    alignment::Vertical,
    border::Radius,
    widget::{
        Column, Row as RowWidget, Space, Stack, button, button::Status, container, image,
        text::Wrapping,
    },
};
use sottomano_app_integration::window_caption::{WindowCaption, WindowLabel};
use sottomano_compositor_model::compositor_window_facts::{Urgency, WindowFocus, WindowTiling};
use sottomano_toml_config::Config;

use crate::{
    hover_cards::{
        PopupMessage,
        hover_card_body::hover_card_figure_payloads::{
            PlacedPreviewTile, PreviewTile, TileIcon, TileThumbnail, WorkspaceArrangement,
            WorkspacePreview,
        },
    },
    icon_catalog::{
        drawable_icon_catalog::IconLookup,
        favicons::Favicons,
        window_icons::{WindowAssets, window_icon},
    },
    window_list::window_title::WindowTitle,
};

const TILE_LABEL_WIDTH_RATIO: f32 = 2.5;
const FLOATING_SHADOW_ALPHA: f32 = 0.45;
const FLOATING_SHADOW_OFFSET: Vector = Vector::new(0.0, 2.0);
const FLOATING_SHADOW_BLUR_PX: f32 = 6.0;

pub struct WorkspaceSchematic<'view> {
    preview: &'view WorkspacePreview,
    config: &'view Config,
    favicons: &'view Favicons,
}

impl<'view> WorkspaceSchematic<'view> {
    #[must_use]
    pub fn new(
        preview: &'view WorkspacePreview,
        config: &'view Config,
        assets: WindowAssets<'view>,
    ) -> Self {
        Self {
            preview,
            config,
            favicons: assets.favicons,
        }
    }

    #[must_use]
    pub fn view(self) -> Element<'static, PopupMessage> {
        match &self.preview.arrangement {
            WorkspaceArrangement::ScrollingColumns { columns, floating } => {
                self.scrolling_columns_view(columns, floating)
            }
            WorkspaceArrangement::ScreenGeometry { tiles } => self.screen_geometry_view(tiles),
        }
    }

    fn scrolling_columns_view(
        &self,
        columns: &[Vec<PreviewTile>],
        floating: &[PreviewTile],
    ) -> Element<'static, PopupMessage> {
        let mut rows = vec![
            RowWidget::with_children(columns.iter().map(|column| self.column(column)))
                .spacing(self.tile_gap())
                .into(),
        ];
        if !floating.is_empty() {
            rows.push(
                RowWidget::with_children(floating.iter().map(|tile| self.tile(tile)))
                    .spacing(self.tile_gap())
                    .into(),
            );
        }
        Column::with_children(rows).spacing(self.tile_gap()).into()
    }

    fn screen_geometry_view(&self, tiles: &[PlacedPreviewTile]) -> Element<'static, PopupMessage> {
        let scale = self.config.workspace_switcher.preview_scale;
        Stack::with_children(tiles.iter().map(|placed| {
            container(self.tile(&placed.tile))
                .padding(Padding {
                    top: placed.offset.y * scale,
                    left: placed.offset.x * scale,
                    right: 0.0,
                    bottom: 0.0,
                })
                .into()
        }))
        .into()
    }

    fn tile_gap(&self) -> f32 {
        self.preview.app_window_layout.gaps_px * self.config.workspace_switcher.preview_scale
    }

    fn column(&self, tiles: &[PreviewTile]) -> Element<'static, PopupMessage> {
        Column::with_children(tiles.iter().map(|tile| self.tile(tile)))
            .spacing(self.tile_gap())
            .into()
    }

    fn tile(&self, tile: &PreviewTile) -> Element<'static, PopupMessage> {
        let scale = self.config.workspace_switcher.preview_scale;
        let side = self.config.theme.font.icon_size_px;
        let width = (tile.tile_size.width * scale).max(side);
        let height = (tile.tile_size.height * scale).max(side);

        let resolved_icon = match &tile.icon {
            TileIcon::Resolved(icon) => IconLookup::Drawable(icon),
            TileIcon::Pending => IconLookup::Pending,
            TileIcon::Missing => IconLookup::Missing,
        };
        let icon = window_icon(
            self.favicons,
            tile.caption.favicon_key(),
            resolved_icon,
            side,
            self.config,
        );
        let label = match &tile.caption {
            WindowCaption::Labelled(label) if width >= side * TILE_LABEL_WIDTH_RATIO => {
                Some(self.label(label))
            }
            WindowCaption::Labelled(_) | WindowCaption::Unlabelled => None,
        };
        let caption_row = container(
            RowWidget::with_children(iter::once(icon).chain(label).collect::<Vec<_>>())
                .spacing(self.config.theme.spacing.item_gap)
                .align_y(Vertical::Center),
        )
        .width(width)
        .clip(true);
        let outline_width = self.config.theme.line_widths.outlines_and_dividers;
        let hovered_outline_width = self.config.theme.line_widths.sliders_progress_and_markers;
        let corner_radius_px = self.preview.app_window_layout.window_corner_radius_px;
        let frame_radius = Radius::from(corner_radius_px);
        let thumbnail_radius = Radius::from((corner_radius_px - hovered_outline_width).max(0.0));
        let window_face: Element<'static, PopupMessage> = match &tile.thumbnail {
            TileThumbnail::Captured(window_image) => image(window_image.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Cover)
                .border_radius(thumbnail_radius)
                .into(),
            TileThumbnail::Uncaptured => Space::new().into(),
        };

        let outline = tile_outline(tile);
        let tile_layer = match tile.tiling {
            WindowTiling::Floating => TileLayer::Floating,
            WindowTiling::Tiled => TileLayer::Tiled,
        };

        let window_frame = button(window_face)
            .width(width)
            .height(height)
            .padding(hovered_outline_width)
            .clip(true)
            .on_press(PopupMessage::FocusWindow(tile.window))
            .style(move |theme, status| {
                let hovered = matches!(status, Status::Hovered | Status::Pressed);
                let fill = if hovered {
                    background_strong_color(theme)
                } else {
                    background_weak_color(theme)
                };
                button::Style {
                    background: Some(fill.into()),
                    text_color: text_color(theme),
                    border: if hovered {
                        thin_outline(primary_color(theme), hovered_outline_width)
                    } else {
                        thin_outline(outline(theme), outline_width)
                    }
                    .rounded(frame_radius),
                    shadow: floating_lift(theme, tile_layer),
                    ..button::Style::default()
                }
            });
        Column::new()
            .push(caption_row)
            .push(window_frame)
            .spacing(self.config.theme.spacing.item_gap)
            .into()
    }

    fn label(&self, label: &WindowLabel) -> Element<'static, PopupMessage> {
        WindowTitle::new(label, self.config)
            .size(self.config.theme.font.small_text_size_px)
            .wrapping(Wrapping::None)
            .into()
    }
}

fn tile_outline(tile: &PreviewTile) -> fn(&Theme) -> Color {
    match (tile.urgency, tile.focus) {
        (Urgency::Urgent, _) => danger_color,
        (Urgency::NotUrgent, WindowFocus::Focused) => primary_color,
        (Urgency::NotUrgent, WindowFocus::Unfocused) => secondary_text_color,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TileLayer {
    Floating,
    Tiled,
}

fn floating_lift(theme: &Theme, tile_layer: TileLayer) -> Shadow {
    if tile_layer == TileLayer::Tiled {
        return Shadow::default();
    }
    Shadow {
        color: background_color(theme).scale_alpha(FLOATING_SHADOW_ALPHA),
        offset: FLOATING_SHADOW_OFFSET,
        blur_radius: FLOATING_SHADOW_BLUR_PX,
    }
}
