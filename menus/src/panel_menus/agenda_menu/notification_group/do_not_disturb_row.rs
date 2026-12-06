use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    shell_theme::status_look::StatusLook,
};

use super::{NotificationGroup, NotificationGroupMessage};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        agenda_menu::{
            notification_group::NotificationGroupNode,
            quiet_schedule_group::{QuietScheduleGroup, quiet_window::QuietPhase},
        },
        menu_routing::PanelMenusMessage,
    },
};

#[derive(Clone, Copy)]
struct DoNotDisturbStatus {
    quiet_phase: QuietPhase,
}

fn do_not_disturb_indicator<'indicator>(status: DoNotDisturbStatus) -> GroupIndicator<'indicator> {
    GroupIndicator::glyph_only("Do not disturb", Phosphor::Prohibit(Weight::Regular).into())
        .with_status_look(StatusLook::from(status.quiet_phase))
        .with_hover_card(Box::new(|_| Vec::new()))
}

impl NotificationGroup {
    pub(super) fn do_not_disturb_row(
        quiet_phase: QuietPhase,
        quiet_schedule: &QuietScheduleGroup,
    ) -> GroupIndicator<'_> {
        do_not_disturb_indicator(DoNotDisturbStatus { quiet_phase })
            .on_switch_press(
                quiet_phase,
                match quiet_phase {
                    QuietPhase::Active => "end do not disturb now",
                    QuietPhase::Inactive => "start do not disturb now",
                },
                NotificationGroupMessage::ToggleDoNotDisturb,
            )
            .with_hover_card(Box::new(move |clock| {
                quiet_schedule.do_not_disturb_hover_card(clock)
            }))
    }
}

pub struct DoNotDisturbRow<'model> {
    pub group: NotificationGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for DoNotDisturbRow<'model> {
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
