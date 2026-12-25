use std::time::Duration;

use corredo::transitions::{DepartingPane, SlideBand, SwapPane, sliding_pane_swap, transition};
use iced::{Animation, Element, animation::Easing};
use sottomano_compositor_model::compositor_ids::WorkspaceId;
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;
use sottomano_toml_config::screen_edges::Position;

use super::{WindowList, WindowListInteraction, shown_workspace};
use crate::{
    desktop_panels::panel_slot_drag::{PanelSlotContext, window_source_workspace},
    icon_catalog::window_icons::WindowAssets,
    window_list::window_sounds::WindowSounds,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ShownWorkspace {
    pub(super) workspace_id: WorkspaceId,
    pub(super) workspace_index: u8,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum WorkspaceSlide {
    Settled,
    Sliding { departed: ShownWorkspace },
}

#[derive(Debug, Clone)]
pub(super) struct OutputWorkspaces {
    pub(super) shown: ShownWorkspace,
    pub(super) workspace_slide: WorkspaceSlide,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum DepartingWorkspace {
    Absent,
    SlidingAway { departed: ShownWorkspace },
}

pub(super) fn workspace_slide_animation(slide_duration: Duration) -> Animation<bool> {
    Animation::new(false)
        .easing(Easing::EaseOutCubic)
        .duration(slide_duration)
}

pub(super) fn panel_slide_band(slot_context: PanelSlotContext<'_>) -> SlideBand {
    let frame_depth_px = slot_context.config.desktop_panels.height;
    let float_offset_px = slot_context.panel_float_offset_px;
    let window_gap_px = slot_context.compositor_window_gaps_px;
    match slot_context.edge {
        Position::Top => SlideBand::AlongTopEdge {
            frame_depth_px,
            float_offset_px,
            window_gap_px,
        },
        Position::Bottom => SlideBand::AlongBottomEdge {
            frame_depth_px,
            float_offset_px,
            window_gap_px,
        },
        Position::Left => SlideBand::OwnBounds,
    }
}

pub(super) fn workspace_index(
    compositor: &workspace_window_snapshot::Snapshot,
    output: &str,
    workspace: WorkspaceId,
) -> u8 {
    compositor
        .workspaces_for_output(output)
        .iter()
        .find(|indicator| indicator.id == workspace)
        .map_or(0, |indicator| indicator.idx)
}

impl WindowList {
    pub fn observe_active_workspaces(
        &mut self,
        compositor: &workspace_window_snapshot::Snapshot,
        slide_duration: Duration,
    ) {
        compositor
            .active_workspace_ids_by_output()
            .for_each(|active| {
                let arrived = ShownWorkspace {
                    workspace_id: active.workspace_id,
                    workspace_index: workspace_index(
                        compositor,
                        active.output,
                        active.workspace_id,
                    ),
                };
                self.observe_output(active.output, arrived, slide_duration);
            });
    }

    fn observe_output(&mut self, output: &str, arrived: ShownWorkspace, slide_duration: Duration) {
        match self.output_workspaces.get_mut(output) {
            Some(observed) if observed.shown.workspace_id != arrived.workspace_id => {
                observed.workspace_slide = if slide_duration.is_zero() {
                    WorkspaceSlide::Settled
                } else {
                    WorkspaceSlide::Sliding {
                        departed: observed.shown,
                    }
                };
                observed.shown = arrived;
            }
            Some(observed) => observed.shown = arrived,
            None => {
                self.output_workspaces.insert(
                    output.to_owned(),
                    OutputWorkspaces {
                        shown: arrived,
                        workspace_slide: WorkspaceSlide::Settled,
                    },
                );
            }
        }
    }

    pub fn settle_workspace_slide(&mut self, output: &str) {
        if let Some(observed) = self.output_workspaces.get_mut(output) {
            observed.workspace_slide = WorkspaceSlide::Settled;
        }
    }

    pub(super) fn departing_workspace(
        &self,
        output: &str,
        arriving_workspace: WorkspaceId,
    ) -> DepartingWorkspace {
        match self.output_workspaces.get(output) {
            Some(OutputWorkspaces {
                workspace_slide: WorkspaceSlide::Sliding { departed },
                ..
            }) if departed.workspace_id != arriving_workspace => DepartingWorkspace::SlidingAway {
                departed: *departed,
            },
            Some(_) | None => DepartingWorkspace::Absent,
        }
    }

    #[must_use]
    pub fn view<'view>(
        &'view self,
        compositor: &'view workspace_window_snapshot::Snapshot,
        icons: WindowAssets<'view>,
        sounds: WindowSounds<'view>,
        output: &'view str,
        slot_context: PanelSlotContext<'view>,
    ) -> Option<Element<'view, WindowListInteraction>> {
        let workspace = shown_workspace(compositor, output, &slot_context.drag)?;
        let departing = match self.departing_workspace(output, workspace) {
            DepartingWorkspace::SlidingAway { departed }
                if window_source_workspace(&slot_context.drag).is_none() =>
            {
                DepartingWorkspace::SlidingAway { departed }
            }
            DepartingWorkspace::SlidingAway { .. } | DepartingWorkspace::Absent => {
                DepartingWorkspace::Absent
            }
        };
        if compositor.windows_on_workspace(workspace).is_empty()
            && departing == DepartingWorkspace::Absent
        {
            return None;
        }
        let slide_duration = slot_context.config.window_list.workspace_slide_duration;
        Some(
            transition(
                true,
                move || workspace_slide_animation(slide_duration),
                move |animation: &Animation<bool>, now| -> Element<'view, WindowListInteraction> {
                    let arriving = SwapPane {
                        identity: workspace,
                        slide_order: workspace_index(compositor, output, workspace),
                        content: self.workspace_row(
                            compositor,
                            icons,
                            sounds,
                            workspace,
                            slot_context,
                        ),
                    };
                    let departing_pane = match departing {
                        DepartingWorkspace::SlidingAway { departed } => DepartingPane::Departing {
                            pane: SwapPane {
                                identity: departed.workspace_id,
                                slide_order: departed.workspace_index,
                                content: self.workspace_row(
                                    compositor,
                                    icons,
                                    sounds,
                                    departed.workspace_id,
                                    slot_context,
                                ),
                            },
                            slide_progress: animation.interpolate(0.0, 1.0, now),
                        },
                        DepartingWorkspace::Absent => DepartingPane::Absent,
                    };
                    sliding_pane_swap(arriving, departing_pane)
                        .faded_into(slot_context.panel_frame_style)
                        .sliding_within(panel_slide_band(slot_context))
                        .into()
                },
            )
            .key(workspace)
            .on_finish(WindowListInteraction::WorkspaceSlideSettled(
                output.to_owned(),
            ))
            .into(),
        )
    }
}
