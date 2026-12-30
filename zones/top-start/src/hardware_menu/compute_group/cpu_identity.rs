use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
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

pub struct CpuIdentity {
    pub state: ChildState,
    pub sections: BTreeMap<CpuIdentitySection, SectionNode<CpuIdentity>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuIdentitySection {
    Hardware,
}

impl Default for CpuIdentity {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                CpuIdentitySection::Hardware,
                SectionNode::<CpuIdentity>::listed(HostHardwareSource::NAME, hardware_section),
            )]),
        }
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

impl Index<CpuIdentitySection> for CpuIdentity {
    type Output = SectionNode<CpuIdentity>;

    fn index(&self, section: CpuIdentitySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuIdentity {
    type ChildKey = CpuIdentitySection;
    type Child = SectionNode<CpuIdentity>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuIdentitySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuIdentity {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ComputeInput<'_>, _clock: Clock) -> Presence {
        match input
            .hardware
            .get()
            .map(|hardware| &hardware.cpu.identity.name)
        {
            Some(HardwareText::Reported(_)) => Presence::Listed,
            Some(HardwareText::Unreported) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::IdentificationCard(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        let unbranded_glyph = self.node_glyph();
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
