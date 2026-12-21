use iced::{Task, window::Id};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{MenuFocus, NodeStateMessage},
    group_menus::group_menu_state::{GroupMenuPin, HoveredNode},
};
use sottomano_surfaces::{
    background_runtime::layer_surfaces::PanelEdge,
    desktop_panels::pointer_drag::PointerDrag,
    hover_cards::{
        AnchorEvent, HoverCardMessage, HoverTarget, PointerPresence, PopupKind,
        hover_card_surfaces::{HideDue, HoverEffect},
        hover_card_transition::CardRetention,
        laid_out_anchors::WidgetLiveness,
        menu_key_hints::MenuHints,
    },
    menu_handles::node_key::NodeKey,
    window_list::WindowInspection,
    workspace_switcher::captured_window_images::workspace_window_capture,
};
use sottomano_toml_config::screen_edges::Position;
use tokio::time::sleep_until;

use crate::{desktop_shell::DesktopShell, shell_message::Message};

const HOVER_LOG_TARGET: &str = "sottomano::hover_cards";

fn hide_popup_at(hide_due: HideDue) -> Task<Message> {
    let HideDue { kind, due } = hide_due;
    Task::future(async move {
        sleep_until(due.into()).await;
        Message::HoverCardHideElapsed(kind)
    })
}

struct PopupPlacement {
    kind: PopupKind,
    parent: PanelEdge,
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub fn update_hover_card(&mut self, msg: HoverCardMessage) -> Task<Message> {
        match msg {
            HoverCardMessage::OnSurface {
                surface,
                position,
                event,
            } => self.on_surface_event(surface, position, *event),
            HoverCardMessage::ShownWidgetDropped(kind) => Task::done(Message::from(
                HoverCardMessage::ConfirmShownWidgetDropped(kind),
            )),
            HoverCardMessage::ConfirmShownWidgetDropped(kind) => {
                if self.hover_card.shown_widget_liveness(kind) == WidgetLiveness::Dropped {
                    self.dismiss_popup(kind)
                } else {
                    Task::none()
                }
            }
            HoverCardMessage::DismissHeldOpen => {
                self.hover_card.menu_hints = MenuHints::Hidden;
                if self.hover_card.menu.transition.shown_retention()
                    == CardRetention::UntilDismissed
                {
                    self.dismiss_menu()
                } else {
                    Task::none()
                }
            }
            HoverCardMessage::SwitchIntentElapsed(kind) => {
                let Some(pending) = self.hover_card.take_pending_switch(kind) else {
                    tracing::trace!(target: HOVER_LOG_TARGET, "dropped deferred switch: no pending switch or its widget is gone");
                    return Task::none();
                };
                tracing::trace!(target: HOVER_LOG_TARGET, target = ?pending.target, "opened deferred switch");
                self.open_popup(kind, &pending.parent, pending.target)
            }
            unanchored @ HoverCardMessage::Anchor(_) => {
                tracing::trace!(target: HOVER_LOG_TARGET, message = ?unanchored, "dropped: reached the shell without its surface and screen edge");
                Task::none()
            }
            pointer_crossing @ (HoverCardMessage::EnterPopup(_)
            | HoverCardMessage::ExitPopup(_)) => {
                tracing::trace!(target: HOVER_LOG_TARGET, message = ?pointer_crossing, "pointer crossed a popup edge");
                self.hover_card
                    .update(pointer_crossing, self.clock.instant)
                    .map_or_else(Task::none, hide_popup_at)
            }
            other => self
                .hover_card
                .update(other, self.clock.instant)
                .map_or_else(Task::none, hide_popup_at),
        }
    }

    fn on_surface_event(
        &mut self,
        surface: Id,
        position: Position,
        event: AnchorEvent,
    ) -> Task<Message> {
        match event {
            AnchorEvent::LaidOut(widget_anchor) => {
                let Some(output) = self.surfaces.get(&surface).map(|host| host.output.clone())
                else {
                    return Task::none();
                };
                self.hover_card
                    .remember_anchor(
                        &PanelEdge { output, position },
                        widget_anchor,
                        self.clock.instant,
                    )
                    .map_or_else(Task::none, hide_popup_at)
            }
            AnchorEvent::Entered { target } => {
                if self.hover_card.menu.transition.shown_retention()
                    == CardRetention::UntilDismissed
                {
                    tracing::trace!(target: HOVER_LOG_TARGET, ?target, ?position, "ignored: a menu is held open");
                    return Task::none();
                }
                let Some(PopupPlacement { kind, parent }) =
                    self.popup_placement(surface, position, &target)
                else {
                    return Task::none();
                };
                if let Some(intent_elapsed) = self.hover_card.defer_switch(kind, &parent, &target) {
                    tracing::trace!(target: HOVER_LOG_TARGET, ?target, ?position, "deferred switch");
                    return intent_elapsed.map(Message::from);
                }
                tracing::trace!(target: HOVER_LOG_TARGET, ?target, ?position, ?kind, "opened");
                self.open_popup(kind, &parent, target)
            }
            AnchorEvent::HandlePointed { target, pointing } => {
                self.follow_menu_handle_pointer(surface, position, target, pointing)
            }
            AnchorEvent::HandlePressed { target } => {
                self.toggle_menu_of_handle(surface, position, target)
            }
        }
    }

    fn open_popup(
        &mut self,
        kind: PopupKind,
        parent: &PanelEdge,
        target: HoverTarget,
    ) -> Task<Message> {
        match kind {
            PopupKind::Tooltip => {
                let _menu_dismissed = self.dismiss_menu();
            }
            PopupKind::Menu => {
                let _tooltip_dismissed = self.dismiss_tooltip();
            }
        }
        let thumbnail_capture = if let HoverTarget::Workspace(workspace) = &target {
            workspace_window_capture(
                &self.compositor_backend,
                &self.window_snapshot,
                *workspace,
                self.config.workspace_switcher.preview_scale,
            )
            .map(Message::WorkspaceSwitcher)
        } else {
            Task::none()
        };
        self.hover_card.open(kind, parent, target);
        thumbnail_capture
    }

    fn open_menu_until_dismissed(&mut self, parent: &PanelEdge, target: HoverTarget) {
        let _tooltip_dismissed = self.dismiss_tooltip();
        self.hover_card.open_menu_until_dismissed(parent, target);
    }

    fn follow_menu_handle_pointer(
        &mut self,
        surface: Id,
        position: Position,
        target: HoverTarget,
        pointing: PointerPresence,
    ) -> Task<Message> {
        let Some(output) = self.surfaces.get(&surface).map(|host| host.output.clone()) else {
            return Task::none();
        };
        if pointing == PointerPresence::NotPointedAt {
            return self
                .hover_card
                .update(HoverCardMessage::Exit { target }, self.clock.instant)
                .map_or_else(Task::none, hide_popup_at);
        }
        let Some(PopupPlacement { parent, .. }) = self.popup_placement(surface, position, &target)
        else {
            return Task::none();
        };
        match self.hover_card.hover_effect(&target, &output) {
            HoverEffect::SwitchesMenu => {
                self.open_menu_until_dismissed(&parent, target);
                Task::none()
            }
            HoverEffect::KeepsMenu => {
                if self.hover_card.menu.target() != Some(&target)
                    && self.described_hover_card(&target).is_some()
                {
                    self.open_popup(PopupKind::Tooltip, &parent, target)
                } else {
                    Task::none()
                }
            }
        }
    }

    fn toggle_menu_of_handle(
        &mut self,
        surface: Id,
        position: Position,
        target: HoverTarget,
    ) -> Task<Message> {
        if !self.surfaces.contains_key(&surface) {
            return Task::none();
        }
        if self.hover_card.menu.target() == Some(&target) {
            return self.dismiss_menu();
        }
        if let Some(PopupPlacement { parent, .. }) =
            self.popup_placement(surface, position, &target)
        {
            self.open_menu_until_dismissed(&parent, target);
        }
        Task::none()
    }

    pub(crate) fn toggle_menu_at_edge(
        &mut self,
        parent: &PanelEdge,
        target: HoverTarget,
    ) -> Task<Message> {
        if self.hover_card.menu.target() == Some(&target) {
            return self.dismiss_menu();
        }
        self.open_menu_until_dismissed(parent, target);
        Task::none()
    }

    fn popup_placement(
        &self,
        surface: Id,
        position: Position,
        target: &HoverTarget,
    ) -> Option<PopupPlacement> {
        if matches!(self.pointer_drag, PointerDrag::Dragging(_)) {
            tracing::trace!(target: HOVER_LOG_TARGET, ?target, "dropped: a slot is being dragged");
            return None;
        }
        let Some(host) = self.surfaces.get(&surface) else {
            tracing::trace!(target: HOVER_LOG_TARGET, ?target, ?surface, "dropped: unknown surface");
            return None;
        };
        let Some(kind) = self.popup_kind(target) else {
            tracing::trace!(target: HOVER_LOG_TARGET, ?target, "dropped: no popup content");
            return None;
        };
        Some(PopupPlacement {
            kind,
            parent: PanelEdge {
                output: host.output.clone(),
                position,
            },
        })
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub fn leave_popups(&mut self) -> Task<Message> {
        tracing::trace!(target: HOVER_LOG_TARGET, "pointer left the surface");
        Task::batch(
            self.hover_card
                .leave_after_grace(self.clock.instant)
                .map(hide_popup_at),
        )
    }

    pub fn dismiss_tooltip(&mut self) -> Task<Message> {
        let departing = self
            .hover_card
            .tooltip
            .departure(|target| self.described_hover_card(target));
        self.hover_card
            .dismiss_tooltip(departing, self.clock.instant);
        Task::none()
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub fn dismiss_menu(&mut self) -> Task<Message> {
        let departing = self
            .hover_card
            .menu
            .departure(|target| self.menu_content(target).map(|_| ()));
        self.hover_card.dismiss_menu(departing, self.clock.instant);
        Task::none()
    }

    pub fn dismiss_popups(&mut self) -> Task<Message> {
        Task::batch([self.dismiss_tooltip(), self.dismiss_menu()])
    }

    fn dismiss_popup(&mut self, kind: PopupKind) -> Task<Message> {
        match kind {
            PopupKind::Tooltip => self.dismiss_tooltip(),
            PopupKind::Menu => self.dismiss_menu(),
        }
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub fn leave_popup_after_grace(&mut self, kind: PopupKind) -> Task<Message> {
        let now = self.clock.instant;
        tracing::trace!(target: HOVER_LOG_TARGET, ?kind, "hide grace elapsed");
        match kind {
            PopupKind::Tooltip => {
                let departing = self
                    .hover_card
                    .tooltip
                    .departure(|target| self.described_hover_card(target));
                self.hover_card.tooltip.leave_elapsed(now, departing);
            }
            PopupKind::Menu => {
                let departing = self
                    .hover_card
                    .menu
                    .departure(|target| self.menu_content(target).map(|_| ()));
                self.hover_card.menu.leave_elapsed(now, departing);
            }
        }
        Task::none()
    }

    pub(crate) fn hovered_indicator_target(&self) -> Option<HoverTarget> {
        match self.hover_card.menu.target() {
            Some(HoverTarget::Node(NodeKey::Menu(topic))) => Some(
                self.panel_contents
                    .group_menus
                    .inspection
                    .inspected_indicator(*topic)
                    .cloned()
                    .map_or(HoverTarget::Node(NodeKey::Menu(*topic)), HoverTarget::from),
            ),
            Some(menu_target) => Some(menu_target.clone()),
            None => self.hover_card.tooltip.target().cloned(),
        }
    }

    pub(crate) fn menu_focus(&self) -> MenuFocus {
        match self.panel_contents.group_menus.focus() {
            MenuFocus::Closed => match self.hovered_indicator_target() {
                Some(HoverTarget::PinnedOnPanel(panel_pin)) => {
                    MenuFocus::PanelCard(panel_pin.entry)
                }
                Some(_) | None => MenuFocus::Closed,
            },
            menu_focus => menu_focus,
        }
    }

    pub fn refresh_hovered_indicator(&mut self) -> Task<Message> {
        self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Focus(
            self.menu_focus(),
        )))
    }

    pub fn retarget_hover_indicators(&mut self) -> Task<Message> {
        let hovered_target = self.hovered_indicator_target();
        let hovered_node = match &hovered_target {
            Some(HoverTarget::Node(node @ (NodeKey::Row(_) | NodeKey::Group(_)))) => {
                HoveredNode::Node(node.clone())
            }
            Some(HoverTarget::PinnedOnPanel(panel_pin)) => match &panel_pin.entry {
                GroupMenuPin::Item(indicator) => HoveredNode::Node(NodeKey::Row(indicator.clone())),
                GroupMenuPin::Group(group) => HoveredNode::Node(NodeKey::Group(group.clone())),
            },
            Some(_) | None => HoveredNode::Nothing,
        };
        self.panel_contents.group_menus.track_hovered(hovered_node);

        self.panel_contents
            .output_windows
            .follow_window_inspection(
                &self.compositor,
                hovered_target
                    .as_ref()
                    .map_or(WindowInspection::Idle, WindowInspection::from),
                &self.config,
                self.clock,
            )
            .map(Message::OutputWindows)
    }
}
