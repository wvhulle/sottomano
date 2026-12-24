use corredo::{
    gauges::{ColorSegmentTrack, SegmentMarker},
    orientation::Axis,
    theming::{danger_color, primary_color, secondary_text_color},
};
use iced::{Color, Theme};
use sottomano_compositor_model::compositor_window_facts::{Urgency, WindowFocus};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;
use sottomano_toml_config::screen_edges::Position;

use super::WorkspaceSlot;
use crate::desktop_panels::panel_slot_drag::{WindowArrival, window_arrival_on};

const WINDOW_MARKER_SCALE: f32 = 0.01;

#[derive(Clone, Copy)]
pub(super) struct WindowMarkerSpan {
    color: fn(&Theme) -> Color,
    tile_length: f32,
}

pub(super) fn window_marker_track(
    marker_spans: &[WindowMarkerSpan],
    thickness: f32,
    tile_fraction: f32,
    axis: Axis,
) -> ColorSegmentTrack {
    ColorSegmentTrack::new(
        marker_spans
            .iter()
            .map(|span| SegmentMarker {
                color: span.color,
                length: thickness + (span.tile_length - thickness).max(0.0) * tile_fraction,
            })
            .collect(),
        thickness,
        axis,
    )
}

fn window_marker_color(
    window_entry: &workspace_window_snapshot::WinEntry,
    unfocused: fn(&Theme) -> Color,
) -> fn(&Theme) -> Color {
    match (window_entry.urgency, window_entry.focus) {
        (Urgency::Urgent, _) => danger_color,
        (Urgency::NotUrgent, WindowFocus::Focused) => primary_color,
        (Urgency::NotUrgent, WindowFocus::Unfocused) => unfocused,
    }
}

fn window_marker_length(window_entry: &workspace_window_snapshot::WinEntry) -> f32 {
    window_entry.layout.tile_size.0 as f32 * WINDOW_MARKER_SCALE
}

impl WorkspaceSlot<'_> {
    pub(super) fn window_marker_spans(&self) -> Vec<WindowMarkerSpan> {
        let incoming = match window_arrival_on(&self.slot_context.drag, self.workspace.id) {
            WindowArrival::Awaited { window } => self
                .compositor
                .all_windows()
                .find(|window_entry| window_entry.id == window)
                .map(|window_entry| WindowMarkerSpan {
                    color: primary_color,
                    tile_length: window_marker_length(window_entry),
                }),
            WindowArrival::NotAwaited => None,
        };
        let tone = self.tone;
        self.compositor
            .windows_on_workspace(self.workspace.id)
            .iter()
            .map(|window_entry| WindowMarkerSpan {
                color: tone.tint(window_marker_color(window_entry, secondary_text_color)),
                tile_length: window_marker_length(window_entry),
            })
            .chain(incoming)
            .collect()
    }

    pub(super) fn window_markers(&self, marker_edge: Position) -> ColorSegmentTrack {
        window_marker_track(
            &self.window_marker_spans(),
            self.slot_context
                .config
                .theme
                .line_widths
                .sliders_progress_and_markers,
            1.0,
            if marker_edge == Position::Left {
                Axis::Vertical
            } else {
                Axis::Horizontal
            },
        )
    }
}
