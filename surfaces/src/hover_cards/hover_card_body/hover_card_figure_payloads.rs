use corredo::gauges::{DurationTimeline, TimelineDensity};
use gamepad_steer_proxy::front_artwork_geometry::ArtworkPoint;
use iced::{Size, Vector, widget::image};
use iced_controller_diagram::ControllerArtwork;
use sottomano_app_integration::window_caption::WindowCaption;
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_styling_model::AppWindowLayout,
    compositor_window_facts::{Urgency, WindowFocus, WindowTiling},
};
use sottomano_toml_config::severity::Severity;
use uom::si::f64::Ratio;

use super::SectionWidget;
use crate::{
    hover_cards::value_cells::LabeledValue, icon_catalog::drawable_icon_catalog::DrawableIcon,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ControllerCallouts {
    pub artwork: ControllerArtwork,
    pub callouts: Vec<DiagramCallout>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagramCallout {
    pub position: ArtworkPoint,
    pub label: String,
    pub level: Severity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChipletCells {
    pub title: String,
    pub facts: Vec<LabeledValue>,
    pub cores: Vec<PhysicalCoreCells>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalCoreCells {
    pub threads: Vec<ThreadCell>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreadCell {
    pub fill: Ratio,
    pub level: Severity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewTile {
    pub window: WindowId,
    pub caption: WindowCaption,
    pub icon: TileIcon,
    pub tile_size: Size,
    pub focus: WindowFocus,
    pub urgency: Urgency,
    pub tiling: WindowTiling,
    pub thumbnail: TileThumbnail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TileThumbnail {
    Uncaptured,
    Captured(image::Handle),
}

#[derive(Debug, Clone, PartialEq)]
pub enum TileIcon {
    Pending,
    Missing,
    Resolved(DrawableIcon),
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspacePreview {
    pub arrangement: WorkspaceArrangement,
    pub app_window_layout: AppWindowLayout,
}

impl sottomano_system_readings::ShellSource for WorkspacePreview {}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkspaceArrangement {
    ScrollingColumns {
        columns: Vec<Vec<PreviewTile>>,
        floating: Vec<PreviewTile>,
    },
    ScreenGeometry {
        tiles: Vec<PlacedPreviewTile>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPreviewTile {
    pub tile: PreviewTile,
    pub offset: Vector,
}

impl From<WorkspacePreview> for SectionWidget {
    fn from(preview: WorkspacePreview) -> Self {
        SectionWidget::drawn(move |card| card.workspace_schematic(&preview))
    }
}

impl From<ControllerCallouts> for SectionWidget {
    fn from(diagram: ControllerCallouts) -> Self {
        SectionWidget::drawn(move |card| card.controller_diagram(&diagram))
    }
}

pub fn core_grid_widget(chiplets: impl IntoIterator<Item = ChipletCells>) -> SectionWidget {
    let chiplets: Vec<ChipletCells> = chiplets.into_iter().collect();
    SectionWidget::drawn(move |card| card.core_grid(&chiplets))
}

pub fn controller_diagram_widget(
    artwork: ControllerArtwork,
    callouts: impl IntoIterator<Item = DiagramCallout>,
) -> SectionWidget {
    SectionWidget::from(ControllerCallouts {
        artwork,
        callouts: callouts.into_iter().collect(),
    })
}

#[must_use]
pub fn timeline_widget(timeline: DurationTimeline) -> SectionWidget {
    SectionWidget::drawn(move |_| {
        timeline
            .clone()
            .density(TimelineDensity::LabeledColumn)
            .view()
    })
}
