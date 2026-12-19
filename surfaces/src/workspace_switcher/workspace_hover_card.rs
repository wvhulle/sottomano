use iced::{Size, Vector};
use sottomano_compositor_model::{
    compositor_ids::{WindowId, WorkspaceId},
    compositor_styling_model::AppWindowLayout,
    compositor_window_facts::WindowTiling,
};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot::{
    self, WorkspacePlacement,
};
use sottomano_toml_config::Config;

use crate::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{
        Caption, Section, SectionBody, SectionContent, SectionWidget,
        hover_card_figure_payloads::{
            PlacedPreviewTile, PreviewTile, TileIcon, TileThumbnail, WorkspaceArrangement,
            WorkspacePreview,
        },
    },
    icon_catalog::{
        drawable_icon_catalog::{IconCatalog, IconLookup},
        window_icons::resolved_window_icon,
    },
    workspace_switcher::captured_window_images::CapturedWindowImages,
};

#[must_use]
pub fn hover_card(
    snapshot: &workspace_window_snapshot::Snapshot,
    icon_catalog: &IconCatalog,
    app_window_layout: AppWindowLayout,
    workspace: WorkspaceId,
    captured_images: &CapturedWindowImages,
    config: &Config,
    clock: Clock,
) -> Vec<Section> {
    let windows = snapshot.windows_on_workspace(workspace);
    if windows.is_empty() {
        return Vec::new();
    }
    let preview = WorkspacePreview {
        arrangement: workspace_arrangement(icon_catalog, windows, |window| {
            captured_images.tile_thumbnail(window)
        }),
        app_window_layout,
    };
    vec![Section::shell(
        "Layout",
        &preview,
        config,
        clock,
        |preview, _config, _clock| SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Drawn(SectionWidget::from(preview.clone())),
        },
    )]
}

fn workspace_arrangement(
    icon_catalog: &IconCatalog,
    windows: &[workspace_window_snapshot::WinEntry],
    window_thumbnail: impl Fn(WindowId) -> TileThumbnail,
) -> WorkspaceArrangement {
    let tile = |window: &workspace_window_snapshot::WinEntry| {
        preview_tile(icon_catalog, window, window_thumbnail(window.id))
    };
    let has_scrolling_columns = windows.iter().any(|window| {
        window.layout.tiling == WindowTiling::Tiled && window.layout.column().is_some()
    });
    if has_scrolling_columns {
        return WorkspaceArrangement::ScrollingColumns {
            columns: scrolling_columns(windows)
                .into_iter()
                .map(|column| column.into_iter().map(&tile).collect())
                .collect(),
            floating: windows
                .iter()
                .filter(|window| window.layout.tiling == WindowTiling::Floating)
                .map(&tile)
                .collect(),
        };
    }
    WorkspaceArrangement::ScreenGeometry {
        tiles: screen_offsets(windows)
            .into_iter()
            .map(|screen_offset| PlacedPreviewTile {
                tile: tile(screen_offset.window),
                offset: screen_offset.offset,
            })
            .collect(),
    }
}

struct ScreenOffset<'windows> {
    window: &'windows workspace_window_snapshot::WinEntry,
    offset: Vector,
}

fn screen_offsets(windows: &[workspace_window_snapshot::WinEntry]) -> Vec<ScreenOffset<'_>> {
    let positioned: Vec<_> = windows
        .iter()
        .filter_map(|window| match window.layout.placement {
            WorkspacePlacement::ScreenPosition {
                horizontal,
                vertical,
            } => Some((window, horizontal, vertical)),
            WorkspacePlacement::ScrollingTile { .. } | WorkspacePlacement::Unplaced => None,
        })
        .collect();
    let leftmost_edge = positioned
        .iter()
        .map(|(_, horizontal, _)| *horizontal)
        .fold(f64::INFINITY, f64::min);
    let topmost_edge = positioned
        .iter()
        .map(|(_, _, vertical)| *vertical)
        .fold(f64::INFINITY, f64::min);
    positioned
        .into_iter()
        .map(|(window, horizontal, vertical)| ScreenOffset {
            window,
            offset: Vector::new(
                (horizontal - leftmost_edge) as f32,
                (vertical - topmost_edge) as f32,
            ),
        })
        .collect()
}

fn scrolling_columns(
    windows: &[workspace_window_snapshot::WinEntry],
) -> Vec<Vec<&workspace_window_snapshot::WinEntry>> {
    let tiled: Vec<&workspace_window_snapshot::WinEntry> = windows
        .iter()
        .filter(|window| window.layout.tiling == WindowTiling::Tiled)
        .collect();
    tiled
        .chunk_by(|left, right| left.layout.column() == right.layout.column())
        .map(<[&workspace_window_snapshot::WinEntry]>::to_vec)
        .collect()
}

fn preview_tile(
    icon_catalog: &IconCatalog,
    window: &workspace_window_snapshot::WinEntry,
    thumbnail: TileThumbnail,
) -> PreviewTile {
    PreviewTile {
        window: window.id,
        caption: window.caption.clone(),
        icon: match resolved_window_icon(icon_catalog, window) {
            IconLookup::Drawable(icon) => TileIcon::Resolved(icon.clone()),
            IconLookup::Pending => TileIcon::Pending,
            IconLookup::Missing => TileIcon::Missing,
        },
        tile_size: Size::new(
            window.layout.tile_size.0 as f32,
            window.layout.tile_size.1 as f32,
        ),
        focus: window.focus,
        urgency: window.urgency,
        tiling: window.layout.tiling,
        thumbnail,
    }
}
