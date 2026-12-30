use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
        vendor_logo::{DistributionIds, VendorLogo},
    },
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::hostname1_os_identity::{
        Chassis, OperatingSystemIdentity, OperatingSystemIdentitySource,
    },
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

fn kernel_section(system: &OperatingSystemIdentity) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The kernel drives this host's hardware and runs every process above it; a new \
             version takes effect after a reboot."
                .into(),
        ),
        content: SectionContent::Table(dictionary_table(
            [
                Some(LabeledValue::new("Host", system.hostname.clone())),
                Some(LabeledValue::new("Kernel", system.kernel.clone())),
                Some(LabeledValue::new("OS", system.operating_system.clone())),
                match system.chassis {
                    Chassis::Undetermined => None,
                    known_chassis => {
                        Some(LabeledValue::new("Chassis", known_chassis.stored_name()))
                    }
                },
                Some(LabeledValue::new(
                    "Wiki",
                    ValueCell::BrandedLink {
                        label: "Kernel".to_owned(),
                        url: "https://wiki.archlinux.org/title/Kernel".to_owned(),
                        glyph: SimpleIcon::ArchLinux.into(),
                    },
                )),
            ]
            .into_iter()
            .flatten(),
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KernelIndicatorSection {
    OperatingSystem,
}

pub struct KernelIndicator {
    pub state: ChildState,
    pub system: LatestSourceValue<OperatingSystemIdentitySource>,
    pub sections: BTreeMap<KernelIndicatorSection, SectionNode<KernelIndicator>>,
}

impl Default for KernelIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            system: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                KernelIndicatorSection::OperatingSystem,
                SectionNode::<KernelIndicator>::listed(
                    OperatingSystemIdentitySource::NAME,
                    |node, _input, _config, _clock| node.system.section(kernel_section),
                ),
            )]),
        }
    }
}

impl Display for KernelIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::Kernel.fmt(formatter)
    }
}

impl Index<KernelIndicatorSection> for KernelIndicator {
    type Output = SectionNode<KernelIndicator>;

    fn index(&self, section: KernelIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for KernelIndicator {
    type ChildKey = KernelIndicatorSection;
    type Child = SectionNode<KernelIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = KernelIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for KernelIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: LoginSessionInput<'_>, _clock: Clock) -> Presence {
        match self.system.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::LinuxLogo(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LoginSessionReading> {
        let penguin = self.node_glyph();
        let glyph = match self.system.get() {
            Some(system) => DistributionIds {
                distribution_names: &system.distribution_ids,
            }
            .vendor_logo()
            .glyph_or(penguin),
            None => penguin,
        };
        glyph.view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, LoginSessionReading> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.system).view(config, |system| {
            if system.kernel.is_empty() {
                Space::new().into()
            } else {
                panel_text(&config.theme.font, system.kernel.clone()).into()
            }
        }))
    }

    fn update(
        &mut self,
        message: LoginSessionReading,
        _input: LoginSessionInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<LoginSessionReading>> {
        if let LoginSessionReading::System(delivery) = message {
            self.system.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: LoginSessionInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<LoginSessionReading> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(OperatingSystemIdentitySource { system_bus })
                })
                .map(LoginSessionReading::System),
        }
    }
}
