use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::{
    alert_sound_row::AlertSoundRow, do_not_disturb_row::DoNotDisturbRow,
    pending_notifications_row::PendingNotificationsRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
pub mod alert_sound_row;
mod do_not_disturb_row;
pub mod pending_notifications_row;

use iced::Task;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};

use self::{
    alert_sound_row::{AlertSound, alert_sound_row},
    pending_notifications_row::NotificationStatus,
};
use crate::panel_menus::agenda_menu::quiet_schedule_group::QuietScheduleGroup;

#[derive(Debug, Clone, Copy)]
pub enum NotificationGroupMessage {
    ToggleSound,
    ToggleDoNotDisturb,
}

pub enum Action {
    Run(Task<NotificationGroupMessage>),
    ToggleAlertSound,
    ToggleDoNotDisturb,
}

#[derive(Default)]
pub struct NotificationGroup {}

impl NotificationGroup {
    pub fn update(&mut self, message: NotificationGroupMessage) -> Action {
        match message {
            NotificationGroupMessage::ToggleSound => Action::ToggleAlertSound,
            NotificationGroupMessage::ToggleDoNotDisturb => Action::ToggleDoNotDisturb,
        }
    }
}

#[derive(Clone, Copy)]
pub struct NotificationGroupNode<'model> {
    pub status: NotificationStatus,
    pub alert_sound: AlertSound,
    pub quiet_schedule: &'model QuietScheduleGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> NotificationGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Notification)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Notification.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Notification,
            self.status
                .indicator()
                .with_headline_glyph(Phosphor::Tray(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for NotificationGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [group.status.indicator()]
            .into_iter()
            .map(|indicator| {
                Box::new(PendingNotificationsRow { group, indicator }) as BoxedNode<'model>
            })
            .chain(
                [NotificationGroup::do_not_disturb_row(
                    group.status.quiet_phase,
                    group.quiet_schedule,
                )]
                .into_iter()
                .map(|indicator| {
                    Box::new(DoNotDisturbRow { group, indicator }) as BoxedNode<'model>
                }),
            )
            .chain(
                [alert_sound_row(group.alert_sound)]
                    .into_iter()
                    .map(|indicator| {
                        Box::new(AlertSoundRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
