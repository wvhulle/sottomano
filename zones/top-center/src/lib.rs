pub mod agenda_menu;
use iced::{Element, Subscription};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{DrawPlacement, NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleLook},
    menu_update::ShellRequest,
    panel_zones::ZoneHandles,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{HoverCardMessage, latest_source_value::LatestSourceValue},
    notification_toasts::toast_preferences::AlertSound,
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::Config;

use crate::agenda_menu::{
    AgendaMenu,
    menu_routing::{AgendaMenuFromParent, AgendaMenuMessage},
    notification_group::pending_notifications::NotificationStatus,
};

pub struct TopCenterZone {
    pub agenda: AgendaMenu,
}

#[derive(Debug, Clone)]
pub enum TopCenterMessage {
    Agenda(AgendaMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct TopCenterFromParent<'parent> {
    pub handles: ZoneHandles<'parent>,
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
}

impl PanelNode for TopCenterZone {
    type Message = TopCenterMessage;
    type FromParent<'parent> = TopCenterFromParent<'parent>;
    type ParentState<'parent> = &'parent LatestSourceValue<LocationUpdateSource>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        location: Self::ParentState<'node>,
    ) -> Element<'node, TopCenterMessage> {
        let handles = from_parent.handles;
        handles.strip(
            config,
            [handles.menu_pill(
                config,
                GroupMenuTopic::Agenda,
                MenuHandleLook::default(),
                TopCenterMessage::Handle,
                self.agenda
                    .view(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        AgendaMenuFromParent {
                            status: from_parent.status,
                            alert_sound: from_parent.alert_sound,
                        },
                        location,
                    )
                    .map(TopCenterMessage::Agenda),
            )],
        )
    }

    fn update(
        &mut self,
        message: TopCenterMessage,
        config: &Config,
        clock: Clock,
        location: Self::ParentState<'_>,
    ) -> NodeAction<TopCenterMessage> {
        match message {
            TopCenterMessage::Agenda(message) => self
                .agenda
                .update(message, config, clock, location)
                .map(TopCenterMessage::Agenda),
            TopCenterMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopCenterMessage::Shared(shared) => NodeAction::Batch(vec![
                self.agenda
                    .update(
                        AgendaMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        location,
                    )
                    .map(TopCenterMessage::Agenda),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        location: Self::ParentState<'_>,
    ) -> Subscription<TopCenterMessage> {
        Subscription::batch([self
            .agenda
            .subscription(config, location)
            .map(TopCenterMessage::Agenda)])
    }
}
