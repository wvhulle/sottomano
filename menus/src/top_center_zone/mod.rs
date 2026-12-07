pub mod agenda_menu;
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::HoverCardMessage,
    notification_toasts::toast_preferences::AlertSound,
};
use sottomano_toml_config::Config;
use strum::IntoStaticStr;

use crate::{
    group_indicators::node_tree::{DrawPlacement, NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleBadge},
    panel_menus::{menu_update::ShellRequest, panel_zones::ZoneHandles},
    top_center_zone::agenda_menu::{
        AgendaMenu,
        menu_routing::{AgendaMenuFromParent, AgendaMenuMessage},
        notification_group::pending_notifications::NotificationStatus,
    },
};

pub struct TopCenterZone {
    pub agenda: AgendaMenu,
}

#[derive(Debug, Clone, IntoStaticStr)]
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
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TopCenterMessage> {
        let handles = from_parent.handles;
        handles.strip(
            config,
            [handles.menu_pill(
                config,
                GroupMenuTopic::Agenda,
                MenuHandleBadge::Unbadged,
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
                        (),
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
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TopCenterMessage> {
        match message {
            TopCenterMessage::Agenda(message) => self
                .agenda
                .update(message, config, clock, ())
                .map(TopCenterMessage::Agenda),
            TopCenterMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopCenterMessage::Shared(shared) => NodeAction::Batch(vec![
                self.agenda
                    .update(AgendaMenuMessage::Shared(shared.clone()), config, clock, ())
                    .map(TopCenterMessage::Agenda),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<TopCenterMessage> {
        Subscription::batch([self
            .agenda
            .subscription(config, ())
            .map(TopCenterMessage::Agenda)])
    }
}
