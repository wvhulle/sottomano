use iced_exwlshell::SurfaceRegionsCollector;
use sottomano_compositor_model::compositor_requests::{
    CompositorRequest, CompositorRequestFailure,
};
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    appearance_presets::AppearancePreset, group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, layer_surfaces::SurfaceRequest},
    hover_cards::{HoverCardMessage, PopupKind, PopupMessage},
    notification_toasts::toast_messages::NotificationMessage,
    window_list::OutputWindowsMessage,
    workspace_switcher::WorkspacesMessage,
};

#[derive(Debug)]
pub enum ShowcaseMessage {
    Frame(Clock),
    PanelMenus(PanelMenusMessage),
    AppearancePresetApplied(AppearancePreset),
    OutputWindows(OutputWindowsMessage),
    NodeStates(GroupMenuMessage),
    HoverCardHideElapsed(PopupKind),
    Notification(NotificationMessage),
    SurfaceRegionsCollected(SurfaceRegionsCollector),
    Interaction(ShowcaseInteraction),
}

#[derive(Debug, Clone)]
pub enum ShowcaseInteraction {
    Group(IndicatorGroupInteraction),
    Popup(PopupMessage),
    Notification(NotificationMessage),
    OutsideShowcase,
}

impl From<ShowcaseInteraction> for ShowcaseMessage {
    fn from(interaction: ShowcaseInteraction) -> Self {
        ShowcaseMessage::Interaction(interaction)
    }
}

impl From<HoverCardMessage> for ShowcaseInteraction {
    fn from(hover_card: HoverCardMessage) -> Self {
        ShowcaseInteraction::Popup(PopupMessage::HoverCard(hover_card))
    }
}

impl From<IndicatorGroupInteraction> for ShowcaseInteraction {
    fn from(group_interaction: IndicatorGroupInteraction) -> Self {
        ShowcaseInteraction::Group(group_interaction)
    }
}

impl From<GroupEvent> for ShowcaseInteraction {
    fn from(event: GroupEvent) -> Self {
        match event {
            GroupEvent::Interaction(interaction) => ShowcaseInteraction::Group(interaction),
            GroupEvent::Popup(popup) => ShowcaseInteraction::Popup(popup),
        }
    }
}

impl From<WorkspacesMessage> for ShowcaseInteraction {
    fn from(workspaces_message: WorkspacesMessage) -> Self {
        match workspaces_message {
            WorkspacesMessage::HoverCard(hover_card) => ShowcaseInteraction::from(hover_card),
            WorkspacesMessage::Drag(_)
            | WorkspacesMessage::RestoreOrder { .. }
            | WorkspacesMessage::ToggleEmptyWorkspaces
            | WorkspacesMessage::Focus(_) => ShowcaseInteraction::OutsideShowcase,
        }
    }
}

impl From<PopupMessage> for ShowcaseInteraction {
    fn from(popup_message: PopupMessage) -> Self {
        ShowcaseInteraction::Popup(popup_message)
    }
}

impl From<NotificationMessage> for ShowcaseInteraction {
    fn from(notification: NotificationMessage) -> Self {
        ShowcaseInteraction::Notification(notification)
    }
}

impl From<SurfaceRequest> for ShowcaseInteraction {
    fn from(_surface_request: SurfaceRequest) -> Self {
        ShowcaseInteraction::OutsideShowcase
    }
}

impl From<CompositorRequest> for ShowcaseInteraction {
    fn from(_request: CompositorRequest) -> Self {
        ShowcaseInteraction::OutsideShowcase
    }
}

impl From<CompositorRequestFailure> for ShowcaseInteraction {
    fn from(_failure: CompositorRequestFailure) -> Self {
        ShowcaseInteraction::OutsideShowcase
    }
}
