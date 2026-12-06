use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTitle, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::cpu_power_draw::CpuPower;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

use super::{ComputeGroup, ComputeGroupNode, ComputeInteraction, ComputeSource};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

fn watt_text(power: Power) -> String {
    format!("{:.1}", power.into_format_args(watt, Abbreviation))
}

fn package_draw(power: &CpuPower) -> Option<Power> {
    power
        .zones
        .iter()
        .filter(|zone| zone.name.starts_with("package"))
        .map(|zone| zone.draw)
        .reduce(|total, draw| total + draw)
}

fn cpu_power_panel_visibility(power: &CpuPower) -> PanelVisibility {
    if package_draw(power).is_some() {
        PanelVisibility::Shown
    } else {
        PanelVisibility::Hidden
    }
}

pub(super) fn cpu_power_indicator(power: &CpuPower) -> GroupIndicator<'_> {
    let label = match package_draw(power) {
        Some(draw) => ReadoutLabel::Labeled(watt_text(draw)),
        None => ReadoutLabel::Unlabeled,
    };
    GroupIndicator::glyph_only(
        "CPU power draw",
        Phosphor::Lightning(Weight::Regular).into(),
    )
    .with_readout(IndicatorReadout {
        label,
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(cpu_power_panel_visibility(power))
    .with_hover_card(Box::new(move |_| cpu_power_hover_card(power)))
}

pub(super) fn cpu_power_hover_card(power: &CpuPower) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "CPU power draw per RAPL zone".to_owned(),
            "package covers the whole CPU die, core and uncore are parts of it, dram is the \
             memory controller and psys the whole platform where the firmware reports it."
                .to_owned(),
        ),
        dictionary_table(
            power
                .zones
                .iter()
                .map(|zone| LabeledValue::new(zone.name.clone(), Quantity::power(zone.draw))),
        ),
    )]
}

impl ComputeGroup {
    pub(super) fn cpu_power_draw_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.cpu_power_draw
            .get()
            .map(cpu_power_indicator)
            .into_iter()
            .flat_map(GroupIndicator::when_shown)
            .map(|power_row| self.wired_cpu_power_draw_indicator(power_row))
            .collect()
    }

    fn wired_cpu_power_draw_indicator<'view>(
        &'view self,
        power_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        power_indicator
            .with_hover_card(Box::new(move |_| {
                self.cpu_power_draw
                    .sections_described_by(cpu_power_hover_card)
            }))
            .refreshed_by(ComputeInteraction::Refresh(ComputeSource::CpuPowerDraw))
    }
}

pub struct CpuPowerDrawRow<'model> {
    pub group: ComputeGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for CpuPowerDrawRow<'model> {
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
