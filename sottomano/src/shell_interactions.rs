use iced::Task;
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_requests::CompositorRequest,
};
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{ShellReadings, menu_routing::PanelMenusMessage},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{NodeAction, NodeStateChange, NodeStateMessage, NodeTarget},
    group_menus::group_menu_state::{GroupMenuMessage, GroupMenuPin, PanelPin, PanelPinDuration},
    panel_layout::GroupCollapsing,
};
use sottomano_surfaces::{
    background_runtime::background_work::{compositor_request, copy_to_clipboard},
    hover_cards::PopupMessage,
    notification_toasts::toast_messages::NotificationMessage,
    workspace_switcher::{WorkspacesMessage, switcher_state::WorkspaceSwitcherMessage},
};

use crate::{
    desktop_panels::panel_slot_drag::ShellDrag,
    desktop_shell::DesktopShell,
    shell_message::{Message, ShellInteraction},
};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn interact(&mut self, interaction: ShellInteraction) -> Task<Message> {
        match interaction {
            ShellInteraction::Group(group_interaction) => self.interact_group(group_interaction),
            ShellInteraction::PanelMenusOnSurface { origin, message } => {
                let action = self.panel_contents.panel_menus.update(
                    message,
                    ShellReadings {
                        desktop_entries: &self.desktop_entries,
                        icon_catalog: &self.icon_catalog,
                        outputs: &self.outputs,
                        window_placement: &self.window_placement,
                        notification_status: self.notification_status(),
                        menu_overrides: self
                            .panel_contents
                            .group_menus
                            .appearance_group
                            .layer
                            .overrides,
                        workspace_switcher: &self.workspace_switcher,
                        window_list: &self.panel_contents.output_windows.window_list,
                        toast_arrangement: self.notifications.settings.toast_arrangement,
                        menu_output: self.hover_card.menu_output(),
                    },
                    &self.config,
                    self.clock,
                );
                self.apply_node_action(origin.anchored_action(action))
            }
            ShellInteraction::Popup(popup_message) => self.update_popup(popup_message),
            ShellInteraction::Notification(notification) => self.update_notification(notification),
            ShellInteraction::DismissPressed => self.collapse_groups_when_auto_collapsing(),
            ShellInteraction::PointerLeftSurface => {
                self.pointer_drag = ShellDrag::Idle;
                self.leave_popups()
            }
            ShellInteraction::SidebarWidthChanged { window, width } => {
                self.update_sidebar_width(window, width)
            }
            ShellInteraction::EdgePointer {
                window,
                position,
                crossing,
            } => self.cross_edge(window, position, crossing),
            ShellInteraction::Workspaces(workspaces_message) => {
                self.update_workspaces(workspaces_message)
            }
            ShellInteraction::SurfaceRequest(surface_request) => {
                Task::done(Message::from(surface_request))
            }
            ShellInteraction::CompositorRequested(request) => {
                compositor_request(&self.compositor_backend, request)
            }
            ShellInteraction::CompositorRequestFailed(failure) => {
                self.show_compositor_failure(&failure)
            }
        }
    }

    fn update_popup(&mut self, popup_message: PopupMessage) -> Task<Message> {
        match popup_message {
            PopupMessage::HoverCard(hover_card) => self.update_hover_card(hover_card),
            PopupMessage::CopyText(text) => copy_to_clipboard(text),
            PopupMessage::OpenUrl(url) => self.open_url(url),
            PopupMessage::FocusWindow(window) => Task::batch([
                self.dismiss_popups(),
                compositor_request(
                    &self.compositor_backend,
                    CompositorRequest::FocusWindow(window),
                ),
            ]),
            PopupMessage::RefreshHoveredIndicator => self.refresh_hovered_indicator(),
            PopupMessage::OutputWindows(window_interaction) => {
                self.interact_output_windows(window_interaction)
            }
            PopupMessage::ReleaseFromPanel(panel_pin) => self.release_from_panel(panel_pin),
            PopupMessage::ToggleAlertWatch { indicator, current } => {
                self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Addressed(
                    NodeTarget::Row(indicator),
                    NodeStateChange::SetWatch(current.toggled()),
                )))
            }
            PopupMessage::PreviewSound(sound_choice) => {
                self.update_notification(NotificationMessage::PreviewSound(sound_choice))
            }
            PopupMessage::TogglePanelPin(indicator) => {
                self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Addressed(
                    NodeTarget::Row(indicator),
                    NodeStateChange::TogglePin,
                )))
            }
        }
    }

    fn release_from_panel(&mut self, panel_pin: PanelPin) -> Task<Message> {
        let PanelPin {
            entry, duration, ..
        } = panel_pin;
        let PanelPinDuration::Permanent = duration else {
            return Task::none();
        };
        let target = match entry {
            GroupMenuPin::Item(indicator) => NodeTarget::Row(indicator),
            GroupMenuPin::Group(group_key) => NodeTarget::Group(group_key),
        };
        Task::batch([
            self.dismiss_popups(),
            self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Addressed(
                target,
                NodeStateChange::TogglePin,
            ))),
        ])
    }

    fn update_workspaces(&mut self, workspaces_message: WorkspacesMessage) -> Task<Message> {
        match workspaces_message {
            WorkspacesMessage::HoverCard(hover_card) => self.update_hover_card(hover_card),
            WorkspacesMessage::Drag(drag) => self.update_pointer_drag(drag),
            WorkspacesMessage::RestoreOrder { output } => self.restore_workspace_order(&output),
            WorkspacesMessage::ToggleEmptyWorkspaces => {
                self.update_workspace_switcher(WorkspaceSwitcherMessage::ToggleTemporaryReveal)
            }
            WorkspacesMessage::Focus(workspace_id) => compositor_request(
                &self.compositor_backend,
                CompositorRequest::FocusWorkspace(workspace_id),
            ),
        }
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_workspace_switcher(
        &mut self,
        switcher_message: WorkspaceSwitcherMessage,
    ) -> Task<Message> {
        self.workspace_switcher
            .update(switcher_message)
            .map(Message::WorkspaceSwitcher)
    }

    pub(crate) fn collapse_groups_when_auto_collapsing(&mut self) -> Task<Message> {
        self.panel_contents.collapse_when_auto_collapsing();
        match self
            .panel_contents
            .panel_menus
            .bottom_start
            .settings
            .shell_settings
            .panels
            .framing_controls
            .group_collapsing
        {
            GroupCollapsing::StayExpanded => Task::none(),
            GroupCollapsing::OnFocusLoss => self.update_panel_menus(PanelMenusMessage::Shared(
                NodeStateMessage::CollapsePanelGroups,
            )),
        }
    }

    fn interact_group(&mut self, group_interaction: IndicatorGroupInteraction) -> Task<Message> {
        match group_interaction {
            IndicatorGroupInteraction::OutputWindows(interaction) => {
                self.interact_output_windows(interaction)
            }
            IndicatorGroupInteraction::WindowMenuBar(interaction) => {
                self.interact_window_menu_bar(interaction)
            }
            IndicatorGroupInteraction::PanelMenus(message) => self.update_panel_menus(message),
            IndicatorGroupInteraction::GroupMenus(message) => self.update_group_menus(message),
        }
    }

    #[tracing::instrument(level = "trace", skip_all)]
    pub(crate) fn update_group_menus(&mut self, message: GroupMenuMessage) -> Task<Message> {
        let group_menus = &self.panel_contents.group_menus;
        let expanded_before = group_menus.expansions.expanded.clone();
        let action = self.panel_contents.group_menus.update(message);
        let task = group_menu_task(action);
        self.panel_contents.close_collapsed_groups(&expanded_before);
        task
    }
}

fn group_menu_task(action: NodeAction<GroupMenuMessage>) -> Task<Message> {
    match action {
        NodeAction::Run(task) => task.map(Message::NodeStates),
        NodeAction::Batch(actions) => Task::batch(actions.into_iter().map(group_menu_task)),
        NodeAction::None
        | NodeAction::Alerts(_)
        | NodeAction::Raised(_)
        | NodeAction::Notify(_)
        | NodeAction::NotifyWithActions(_)
        | NodeAction::Shell(_) => Task::none(),
    }
}
