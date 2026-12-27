use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    IndexedIndicator, IndicatorNode, IndicatorState, NodeValue, Presence, PressStates, SectionNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody},
        vendor_logo::VendorLogo,
    },
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::udev_hardware_identity::{HardwareText, HostHardwareSource},
};
use sottomano_toml_config::Config;

use super::{ComputeGroup, ComputeIndicatorMessage, ComputeInput};

pub struct CpuIdentity;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuIdentitySection {
    Hardware,
}

pub fn cpu_identity_indicator()
-> IndexedIndicator<CpuIdentity, CpuIdentitySection, (), ComputeGroup> {
    IndexedIndicator {
        node: CpuIdentity,
        sections: BTreeMap::from([(
            CpuIdentitySection::Hardware,
            SectionNode::<CpuIdentity, ComputeGroup>::listed(
                HostHardwareSource::NAME,
                hardware_section,
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for CpuIdentity {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CPU model")
    }
}

fn hardware_section(
    _node: &CpuIdentity,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input
        .hardware
        .section(|hardware| SectionBody::from(&hardware.cpu))
}

impl IndicatorNode<ComputeGroup> for CpuIdentity {
    fn presence(&self, input: ComputeInput<'_>) -> Presence {
        match input
            .hardware
            .get()
            .map(|hardware| &hardware.cpu.identity.name)
        {
            Some(HardwareText::Reported(_)) => Presence::Listed,
            Some(HardwareText::Unreported) | None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        input: ComputeInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        let unbranded_glyph = IconGlyph::from(Phosphor::IdentificationCard(Weight::Regular));
        input
            .hardware
            .get()
            .map_or(unbranded_glyph, |hardware| {
                hardware
                    .cpu
                    .identity
                    .vendor
                    .vendor_logo()
                    .glyph_or(unbranded_glyph)
            })
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: ComputeInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.hardware).view(config, |hardware| {
            match &hardware.cpu.architecture.microarchitecture {
                HardwareText::Reported(microarchitecture) => {
                    panel_text(&config.theme.font, microarchitecture.clone()).into()
                }
                HardwareText::Unreported => Space::new().into(),
            }
        }))
    }
}
