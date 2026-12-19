use std::collections::HashMap;

use iced::{Task, widget::image};
use sottomano_compositor_model::{
    compositor_backend::{CompositorBackend, CompositorFeatureSupport},
    compositor_ids::{WindowId, WorkspaceId},
    compositor_window_state::CompositorWindow,
};
use sottomano_system_readings::desktop_windows_apps::{
    window_thumbnail_capture::{WindowThumbnail, captured_window_thumbnails},
    workspace_window_snapshot,
};

use crate::{
    hover_cards::hover_card_body::hover_card_figure_payloads::TileThumbnail,
    workspace_switcher::switcher_state::WorkspaceSwitcherMessage,
};

pub fn workspace_window_capture(
    compositor: &impl CompositorBackend,
    snapshot: &workspace_window_snapshot::Snapshot,
    workspace: WorkspaceId,
    preview_scale: f32,
) -> Task<WorkspaceSwitcherMessage> {
    if compositor.window_thumbnail_support() == CompositorFeatureSupport::Missing {
        return Task::none();
    }
    let windows: Vec<WindowId> = snapshot
        .windows_on_workspace(workspace)
        .iter()
        .map(|window| window.id)
        .collect();
    if windows.is_empty() {
        return Task::none();
    }
    Task::run(
        captured_window_thumbnails(windows, preview_scale),
        WorkspaceSwitcherMessage::WindowThumbnailCaptured,
    )
}

#[derive(Debug, Default)]
pub struct CapturedWindowImages {
    pub window_images: HashMap<WindowId, image::Handle>,
}

impl CapturedWindowImages {
    pub fn adopt(&mut self, thumbnail: WindowThumbnail) {
        let width = thumbnail.pixels.width();
        let height = thumbnail.pixels.height();
        self.window_images.insert(
            thumbnail.window,
            image::Handle::from_rgba(width, height, thumbnail.pixels.into_raw()),
        );
    }

    pub fn forget_closed_windows(&mut self, open_windows: &HashMap<WindowId, CompositorWindow>) {
        self.window_images
            .retain(|window, _| open_windows.contains_key(window));
    }

    #[must_use]
    pub fn tile_thumbnail(&self, window: WindowId) -> TileThumbnail {
        match self.window_images.get(&window) {
            Some(window_image) => TileThumbnail::Captured(window_image.clone()),
            None => TileThumbnail::Uncaptured,
        }
    }
}
