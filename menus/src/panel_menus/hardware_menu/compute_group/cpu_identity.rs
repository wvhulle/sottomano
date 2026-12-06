use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{hover_card_body::Section, vendor_logo::VendorLogo},
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::host_machine_identity::udev_hardware_identity::{
    CpuModel, HardwareText, HostHardware,
};
use sottomano_toml_config::Config;

use super::{ComputeGroup, ComputeInteraction, ComputeMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Presence},
};

pub(super) fn cpu_model_hover_card(model: &CpuModel) -> Vec<Section> {
    vec![Section::from(model)]
}

pub struct CpuIdentity<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuIdentity<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("CPU model")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let vendor_logo = self
            .compute
            .host_hardware
            .get()
            .and_then(|hardware| hardware.cpu.identity.vendor.vendor_logo());
        NodeIcon::Glyph(vendor_logo.map_or_else(
            || Phosphor::IdentificationCard(Weight::Regular).into(),
            IconGlyph::from,
        ))
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.compute
            .host_hardware
            .sections_described_by(|hardware| cpu_model_hover_card(&hardware.cpu))
    }
}

impl<'model> Indicator<'model> for CpuIdentity<'model> {
    type Reading = HostHardware;

    fn reading(&self) -> Held<'model, HostHardware> {
        Held::from(&self.compute.host_hardware)
    }

    fn listed(&self, hardware: &'model HostHardware) -> Presence {
        match hardware.cpu.identity.name {
            HardwareText::Reported(_) => Presence::Listed,
            HardwareText::Unreported => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        hardware: &'model HostHardware,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match &hardware.cpu.architecture.microarchitecture {
                HardwareText::Reported(microarchitecture) => {
                    ReadoutLabel::Labeled(microarchitecture.clone())
                }
                HardwareText::Unreported => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }
}
