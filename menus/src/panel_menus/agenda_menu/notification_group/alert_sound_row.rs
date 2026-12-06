use iced::{Element, Subscription};
pub use sottomano_surfaces::notification_toasts::toast_preferences::AlertSound;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};

use super::NotificationGroupMessage;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
    },
    panel_menus::{
        agenda_menu::notification_group::NotificationGroupNode, menu_routing::PanelMenusMessage,
    },
};

impl From<AlertSound> for SwitchPosition {
    fn from(alert_sound: AlertSound) -> Self {
        match alert_sound {
            AlertSound::Audible => SwitchPosition::On,
            AlertSound::Silent => SwitchPosition::Off,
        }
    }
}

fn sound_toggle(alert_sound: AlertSound) -> IconToggle {
    IconToggle::new(
        "Notification sound",
        match alert_sound {
            AlertSound::Audible => Phosphor::Bell(Weight::Regular),
            AlertSound::Silent => Phosphor::BellSlash(Weight::Regular),
        },
        alert_sound,
        SwitchPresses {
            turning_on: "play a sound with each notification",
            turning_off: "show notifications silently",
        },
    )
}

pub(super) fn alert_sound_row<'view>(alert_sound: AlertSound) -> GroupIndicator<'view> {
    GroupIndicator::toggle(
        sound_toggle(alert_sound),
        NotificationGroupMessage::ToggleSound,
    )
}

pub struct AlertSoundRow<'model> {
    pub group: NotificationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AlertSoundRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
