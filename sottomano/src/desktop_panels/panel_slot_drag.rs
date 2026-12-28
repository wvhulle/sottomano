use std::mem;

use corredo::drag_reorder::{MoveTracking, drag_pointer_events};
use iced::{Subscription, Task, window::frames};
use sottomano_compositor_model::{
    compositor_backend::{CompositorBackend, CompositorFeatureSupport},
    compositor_ids::{WindowId, WorkspaceId},
    compositor_requests::{CompositorRequest, FocusFollow},
    compositor_window_facts::{WindowWorkspace, WorkspaceActivity},
};
use sottomano_surfaces::{
    background_runtime::background_work::compositor_request,
    desktop_panels::{
        panel_slot_drag::{DragMessage, PanelSlotContext, SlotClick},
        pointer_drag,
        pointer_drag::{
            ActiveDrag, DragOutcome, DragTransition, DragView, DraggedPanelSlot, PointerDrag,
        },
    },
    workspace_switcher::{
        empty_workspace_folding::shown_workspaces,
        switcher_state::{ConfiguredWorkspaceOrder, WorkspacesPlacement},
    },
};
use sottomano_system_readings::desktop_windows_apps::workspace_window_snapshot;
use sottomano_toml_config::screen_edges::Position;
use tokio::time::sleep;

use crate::{
    desktop_shell::{DesktopShell, SpringLoad},
    shell_message::Message,
};

pub type ShellDrag = PointerDrag<SlotClick>;

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[must_use]
    pub fn drag_view(&self) -> DragView {
        let settings = &self.panel_contents.panel_menus.bottom_start.settings;
        let ghost_layer = match self.pointer_drag {
            PointerDrag::Dragging(ActiveDrag {
                item: DraggedPanelSlot::Window { .. },
                ..
            }) => settings.shell_settings.notification_popups.appearance(),
            PointerDrag::Dragging(ActiveDrag {
                item: DraggedPanelSlot::Workspace(_),
                ..
            }) if self.workspace_switcher.placement == WorkspacesPlacement::Sidebar => {
                settings.shell_settings.sidebar.appearance()
            }
            PointerDrag::Idle
            | PointerDrag::Pressed(_)
            | PointerDrag::Held { .. }
            | PointerDrag::Dragging(_) => settings.shell_settings.panels.layer.appearance(),
        };
        DragView::new(&self.pointer_drag, ghost_layer.frame)
    }

    #[must_use]
    pub fn panel_slot_context(&self, edge: Position) -> PanelSlotContext<'_> {
        let panel_appearance = self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .shell_settings
            .panels
            .layer
            .appearance();
        PanelSlotContext {
            config: &self.config,
            edge,
            drag: self.drag_view(),
            clock: self.clock,
            panel_corner_radius_px: panel_appearance.frame.corner_radius_px,
            panel_float_offset_px: self
                .panel_contents
                .panel_menus
                .bottom_start
                .settings
                .shell_settings
                .panels
                .float_offset_px(),
            compositor_window_gaps_px: self
                .panel_contents
                .panel_menus
                .bottom_start
                .settings
                .shell_settings
                .windows
                .app_window_layout()
                .gaps_px,
            panel_frame_style: panel_appearance.frame,
        }
    }

    pub fn pointer_drag_subscription(&self) -> Subscription<Message> {
        let pointer = drag_pointer_events(MoveTracking::from(&self.pointer_drag))
            .map(|event| Message::PointerDrag(DragMessage::Pointer(event)));
        let spring_charging = match self.drag_view().foreign_hover() {
            Some(_) => frames().map(|_| Message::Redraw),
            None => Subscription::none(),
        };
        Subscription::batch([pointer, spring_charging])
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub fn update_pointer_drag(&mut self, msg: DragMessage) -> Task<Message> {
        match msg {
            DragMessage::Pointer(event) => {
                let DragTransition { drag, outcome } = pointer_drag::advance(
                    mem::replace(&mut self.pointer_drag, PointerDrag::Idle),
                    event,
                    self.clock.instant,
                );
                self.pointer_drag = drag;
                self.follow_drag_outcome(outcome)
            }
            DragMessage::HoverSpringLoaded(hover) => {
                let DraggedPanelSlot::Workspace(workspace) = hover.item else {
                    return Task::none();
                };
                if self.drag_view().foreign_hover() != Some(hover) {
                    return Task::none();
                }
                compositor_request(
                    &self.compositor_backend,
                    CompositorRequest::FocusWorkspace(workspace),
                )
            }
        }
    }

    fn follow_drag_outcome(&mut self, outcome: DragOutcome<SlotClick>) -> Task<Message> {
        match outcome {
            DragOutcome::Unchanged => Task::none(),
            DragOutcome::Started => self.dismiss_popups(),
            DragOutcome::Clicked(click) => click_slot(&self.compositor_backend, click),
            DragOutcome::Dropped(drag) => self.drop_dragged(drag),
            DragOutcome::HoveringForeign(hover) => match hover.item {
                DraggedPanelSlot::Workspace(_) => {
                    let (task, handle) = Task::future(sleep(
                        self.config.desktop_panels.slot_drag.spring_load_delay,
                    ))
                    .map(move |()| Message::PointerDrag(DragMessage::HoverSpringLoaded(hover)))
                    .abortable();
                    self.spring_load = SpringLoad::Pending {
                        _abort_on_drop: handle.abort_on_drop(),
                    };
                    task
                }
                DraggedPanelSlot::Window { .. } => {
                    self.spring_load = SpringLoad::Idle;
                    Task::none()
                }
            },
        }
    }

    fn drop_dragged(&mut self, drag: ActiveDrag) -> Task<Message> {
        if let Some(hover) = drag.hovered()
            && let DraggedPanelSlot::Workspace(workspace) = hover.item
            && let DraggedPanelSlot::Window { window, .. } = drag.item
        {
            return self.move_window_to_workspace(window, workspace);
        }
        match drag.reordered_to() {
            Some(to) => self.reorder(drag, to),
            None => Task::none(),
        }
    }

    fn reorder(&mut self, drag: ActiveDrag, to: usize) -> Task<Message> {
        let snapshot = &self.window_snapshot;
        match drag.item {
            DraggedPanelSlot::Workspace(workspace) => {
                let Some(index) = self
                    .surfaces
                    .get(&drag.surface)
                    .and_then(|surface| {
                        shown_workspaces(
                            snapshot,
                            &surface.output,
                            &self.workspace_switcher.empty_workspace_folding,
                        )
                        .get(to)
                        .copied()
                    })
                    .map(|target| usize::from(target.idx))
                else {
                    return Task::none();
                };
                self.reshape_snapshot(|snapshot| snapshot.with_workspace_moved(workspace, index));
                compositor_request(
                    &self.compositor_backend,
                    CompositorRequest::MoveWorkspaceToIndex { workspace, index },
                )
            }
            DraggedPanelSlot::Window { window, workspace } => {
                let Some(index) = snapshot
                    .windows_on_workspace(workspace)
                    .get(to)
                    .and_then(|target| target.layout.column())
                else {
                    return Task::none();
                };
                self.reshape_snapshot(|snapshot| snapshot.with_column_moved(window, index));
                compositor_request(
                    &self.compositor_backend,
                    CompositorRequest::FocusWindow(window),
                )
                .chain(compositor_request(
                    &self.compositor_backend,
                    CompositorRequest::MoveFocusedColumnToIndex(index),
                ))
            }
        }
    }

    pub fn restore_workspace_order(&self, output: &str) -> Task<Message> {
        let ConfiguredWorkspaceOrder::Read(configured) = &self.workspace_switcher.configured_order
        else {
            return Task::none();
        };
        let snapshot = &self.window_snapshot;
        configured
            .restoring_moves(snapshot.workspaces_for_output(output))
            .into_iter()
            .map(|restored| {
                compositor_request(
                    &self.compositor_backend,
                    CompositorRequest::MoveNamedWorkspaceToIndex {
                        name: restored.name,
                        index: restored.index,
                    },
                )
            })
            .fold(Task::none(), Task::chain)
    }

    fn move_window_to_workspace(
        &mut self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Task<Message> {
        if self
            .compositor
            .windows
            .get(&window)
            .is_none_or(|found| found.workspace == WindowWorkspace::OnWorkspace(workspace))
        {
            return Task::none();
        }
        self.reshape_snapshot(|snapshot| {
            snapshot.with_window_moved_to_workspace(window, workspace)
        });
        compositor_request(
            &self.compositor_backend,
            CompositorRequest::MoveWindowToWorkspace {
                window,
                workspace,
                focus_follow: FocusFollow::StayOnCurrent,
            },
        )
    }

    fn reshape_snapshot(
        &mut self,
        reshape: impl FnOnce(workspace_window_snapshot::Snapshot) -> workspace_window_snapshot::Snapshot,
    ) {
        self.window_snapshot = reshape(mem::take(&mut self.window_snapshot));
    }
}

fn click_slot(compositor: &impl CompositorBackend, click: SlotClick) -> Task<Message> {
    match click {
        SlotClick::Workspace {
            activity: WorkspaceActivity::Active | WorkspaceActivity::Focused,
            ..
        } => match compositor.overview_support() {
            CompositorFeatureSupport::Available => {
                compositor_request(compositor, CompositorRequest::ToggleOverview)
            }
            CompositorFeatureSupport::Missing => Task::none(),
        },
        SlotClick::Workspace { id, .. } => {
            compositor_request(compositor, CompositorRequest::FocusWorkspace(id))
        }
        SlotClick::FocusWindow(window) => {
            compositor_request(compositor, CompositorRequest::FocusWindow(window))
        }
        SlotClick::MaximizeColumn => {
            compositor_request(compositor, CompositorRequest::MaximizeFocused)
        }
    }
}
