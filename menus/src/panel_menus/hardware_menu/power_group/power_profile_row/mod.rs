use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};
use sottomano_system_readings::SnapshotSource;

use super::PowerGroupNode;
use crate::group_indicators::{
    group_indicator::IndicatorRefresh,
    indicator_group_content::GroupEvent,
    panel_node::{
        BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode, source_node::SourceNode,
    },
};
mod cpu_tuning_sections;
pub(super) mod power_profile_control;
mod profile_status_sections;

use sottomano_system_readings::battery_power_profiles::cpu_tuning_platform_profile::CpuTuning;
use sottomano_toml_config::Config;

use self::{
    cpu_tuning_sections::cpu_tuning_sections, power_profile_control::PowerProfileInteraction,
};
use super::{PowerBusRequest, PowerGroup, PowerInteraction, PowerRefreshedSource};
use crate::group_indicators::group_indicator::GroupIndicator;

impl PowerGroup {
    pub(super) fn power_profile_rows<'view>(
        &'view self,
        config: &'view Config,
    ) -> Vec<GroupIndicator<'view>> {
        self.power_profile
            .status
            .get()
            .map(|_| self.power_profile_indicator(config))
            .into_iter()
            .collect()
    }

    fn power_profile_indicator<'view>(&'view self, config: &'view Config) -> GroupIndicator<'view> {
        GroupIndicator::slider(&self.power_profile.control, config, |control_message| {
            PowerInteraction::PowerProfile(PowerProfileInteraction::Control(control_message))
        })
        .with_hover_card(Box::new(move |_| {
            let mut sections = self.power_profile.hover_card();
            sections.extend(self.cpu_tuning.sections_described_by(cpu_tuning_sections));
            sections
        }))
        .refreshed_by(PowerInteraction::OnBuses(PowerBusRequest::Refresh(
            PowerRefreshedSource::Profile,
        )))
    }
}

pub struct PowerProfileRow<'model> {
    pub group: PowerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PowerProfileRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = self.group;
        vec![Box::new(SourceNode {
            key: NodeKey::Source {
                owner: Box::new(self.key()),
                source: CpuTuning::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: move || super::cpu_tuning_card_sources(group.config),
        }) as BoxedNode<'model>]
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
