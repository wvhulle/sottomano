use corredo::{
    drag_reorder::{GhostPlacement, drag_ghost},
    transitions::{MotionState, eased_animation, transition},
};
use iced::{
    Animation, Element, Length, Rectangle, Vector,
    widget::{column, container, stack},
    window::Id,
};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    edge_layer_behaviour::EdgeRestingForm, group_indicators::node_tree::NodeAction,
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    desktop_panels::{
        edge_slide::{SlidRest, edge_slide},
        pointer_drag::{DragActivity, DraggedPanelSlot},
    },
    hover_cards::{AnchorEvent, HoverCardMessage, PopupMessage, WidgetAnchor},
    window_list::OutputWindowsInteraction,
    workspace_switcher,
};
use sottomano_toml_config::screen_edges::Position;

use crate::{
    desktop_panels::{bottom_panel::BOTTOM_PANEL, top_panel::TOP_PANEL},
    desktop_shell::DesktopShell,
    screen_outputs::edge_reveal::{EdgeCrossing, EdgeShowing},
    shell_message::{PanelSurfaceOrigin, ShellInteraction},
};

impl PanelSurfaceOrigin {
    fn docked_on_band(&self, anchor: Rectangle) -> Rectangle {
        match self.position {
            Position::Top | Position::Bottom => Rectangle {
                y: anchor.center_y() - self.band_height / 2.0,
                height: self.band_height,
                ..anchor
            },
            Position::Left => anchor,
        }
    }

    fn anchored(&self, event: AnchorEvent) -> HoverCardMessage {
        HoverCardMessage::OnSurface {
            surface: self.surface,
            position: self.position,
            event: Box::new(match event {
                AnchorEvent::LaidOut(widget_anchor) => AnchorEvent::LaidOut(WidgetAnchor {
                    anchor: self.docked_on_band(widget_anchor.anchor + self.origin_in_overlay),
                    ..widget_anchor
                }),
                pointer_event => pointer_event,
            }),
        }
    }

    pub(crate) fn anchored_action(
        &self,
        action: NodeAction<PanelMenusMessage>,
    ) -> NodeAction<PanelMenusMessage> {
        match action {
            NodeAction::Shell(ShellRequest::HoverCard(HoverCardMessage::Anchor(event))) => {
                NodeAction::Shell(ShellRequest::HoverCard(self.anchored(event)))
            }
            NodeAction::Batch(actions) => NodeAction::Batch(
                actions
                    .into_iter()
                    .map(|action| self.anchored_action(action))
                    .collect(),
            ),
            unanchored => unanchored,
        }
    }
}

fn anchor_hover_cards_on_surface(
    origin: PanelSurfaceOrigin,
    content: Element<'_, ShellInteraction>,
) -> Element<'_, ShellInteraction> {
    content.map(move |message| match message {
        ShellInteraction::Popup(PopupMessage::HoverCard(HoverCardMessage::Anchor(event))) => {
            ShellInteraction::from(origin.anchored(event))
        }
        ShellInteraction::Group(IndicatorGroupInteraction::PanelMenus(message)) => {
            ShellInteraction::PanelMenusOnSurface {
                origin: origin.clone(),
                message,
            }
        }
        unanchored => unanchored,
    })
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn monitor_layout<'view>(
        &'view self,
        window: Id,
        output: &'view str,
    ) -> Element<'view, ShellInteraction> {
        let float = self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .shell_settings
            .panels
            .float_offset_px();
        let workspace_sidebar = container(self.slid_onto_edge(
            window,
            Position::Left,
            float,
            move |slide_motion| self.workspace_sidebar(window, output, slide_motion),
        ))
        .align_left(Length::Fill)
        .center_y(Length::Fill);
        stack![
            column![
                self.slid_onto_edge(window, Position::Top, float, move |_| {
                    self.panel_bar_view(&TOP_PANEL, output)
                }),
                workspace_sidebar,
                self.slid_onto_edge(window, Position::Bottom, float, move |_| {
                    self.panel_bar_view(&BOTTOM_PANEL, output)
                }),
            ]
            .padding(float),
            self.hover_card_layer(output),
        ]
        .extend(self.drag_ghost_layer(window, output))
        .into()
    }

    fn slid_onto_edge<'view>(
        &'view self,
        window: Id,
        position: Position,
        float: f32,
        content: impl Fn(MotionState) -> Element<'view, ShellInteraction> + 'view,
    ) -> Element<'view, ShellInteraction> {
        let origin = PanelSurfaceOrigin {
            surface: window,
            position,
            origin_in_overlay: Vector::new(-float, -float),
            band_height: self.config.desktop_panels.height,
        };
        let anchored_content = move |slide_motion| {
            anchor_hover_cards_on_surface(origin.clone(), content(slide_motion))
        };
        let rest = match (
            self.edge_layer_behaviours().edge(position).resting_form,
            position,
        ) {
            (EdgeRestingForm::Shown, _) => return anchored_content(MotionState::Settled),
            (EdgeRestingForm::Compact, Position::Left) => SlidRest::Full,
            (EdgeRestingForm::Compact, Position::Top | Position::Bottom) => SlidRest::Visible {
                thickness_px: self.config.desktop_panels.edge_reveal.sliver,
            },
            (EdgeRestingForm::Hidden, _) => SlidRest::Visible {
                thickness_px: self.config.theme.line_widths.outlines_and_dividers,
            },
        };
        let revealed = self.edge_showing(window, position) == EdgeShowing::Full;
        let morph_duration = self.config.theme.transition_duration;
        let crossed = move |crossing| ShellInteraction::EdgePointer {
            window,
            position,
            crossing,
        };
        transition(
            revealed,
            move || eased_animation(revealed, morph_duration),
            move |animation: &Animation<bool>, now| -> Element<'view, ShellInteraction> {
                let slide_motion = if animation.is_animating(now) || animation.value() != revealed {
                    MotionState::Moving
                } else {
                    MotionState::Settled
                };
                edge_slide(
                    anchored_content(slide_motion),
                    position,
                    rest,
                    animation.interpolate(0.0, 1.0, now),
                    crossed(EdgeCrossing::Entered),
                    crossed(EdgeCrossing::Exited),
                )
                .edge_gap(float)
                .into()
            },
        )
        .into()
    }

    fn drag_ghost_layer<'view>(
        &'view self,
        window: Id,
        output: &'view str,
    ) -> Option<Element<'view, ShellInteraction>> {
        let slot_context = self.panel_slot_context(Position::Bottom);
        let view = slot_context.drag;
        let DragActivity::Dragging(drag) = view.drag else {
            return None;
        };
        if drag.surface != window {
            return None;
        }
        let snapshot = &self.window_snapshot;
        let card = match drag.item {
            DraggedPanelSlot::Workspace(workspace) => {
                workspace_switcher::drag_ghost(snapshot, output, workspace, slot_context)?
                    .map(ShellInteraction::from)
            }
            DraggedPanelSlot::Window { window, .. } => self
                .panel_contents
                .output_windows
                .window_list
                .drag_ghost(
                    snapshot,
                    self.window_assets(),
                    self.panel_contents
                        .panel_menus
                        .top_end
                        .media
                        .window_sounds(),
                    window,
                    slot_context,
                )?
                .map(|message| {
                    ShellInteraction::Group(IndicatorGroupInteraction::OutputWindows(
                        OutputWindowsInteraction::WindowList(message),
                    ))
                }),
        };
        let placement = match drag.item {
            DraggedPanelSlot::Window { .. } => GhostPlacement::BesideCursor {
                gap: self.config.theme.font.icon_size_px,
            },
            DraggedPanelSlot::Workspace(_) => GhostPlacement::UnderCursor,
        };
        Some(drag_ghost(
            card,
            &drag,
            placement,
            self.config.desktop_panels.slot_drag.ghost_scale,
        ))
    }
}
