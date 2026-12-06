use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::cpu_power_draw::CpuPower;
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

use super::{ComputeGroup, ComputeInteraction, ComputeMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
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

pub struct CpuPowerDraw<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuPowerDraw<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("CPU power draw")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Lightning(Weight::Regular).into())
    }

    fn source(&self, _config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuPower>(()).map(ComputeMessage::CpuPowerDraw)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.compute
            .cpu_power_draw
            .sections_described_by(cpu_power_hover_card)
    }
}

impl<'model> Indicator<'model> for CpuPowerDraw<'model> {
    type Reading = CpuPower;

    fn reading(&self) -> Held<'model, CpuPower> {
        Held::from(&self.compute.cpu_power_draw)
    }

    fn listed(&self, power: &'model CpuPower) -> Presence {
        match package_draw(power) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        power: &'model CpuPower,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match package_draw(power) {
                Some(draw) => ReadoutLabel::Labeled(watt_text(draw)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<ComputeMessage, ComputeInteraction> {
        Refresh::Fetch(first_delivery::<CpuPower>(()).map(ComputeMessage::CpuPowerDraw))
    }
}
