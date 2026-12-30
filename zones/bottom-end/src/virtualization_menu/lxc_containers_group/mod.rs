use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{ChildEvent, KeyedGroupMessage, NodeAction},
    process_usage_cells::approximate_memory_text,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{latest_source_value::LatestSourceValue, value_cells::LabeledValue},
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::VirtualizationGroupKey,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::{
    lxc_containers::change_lxc_container, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    Source,
    container_run_state::{ContainerRunState, RunChange},
    container_runtime_facts::ContainerMemoryUse,
    lxc_containers::{
        LxcConfigFile, LxcContainer, LxcContainerListing, LxcContainerListingsSource,
        LxcContainersSource, LxcProbe, LxcProbeSource,
    },
};

use crate::virtualization_menu::{
    container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel, MemberReading,
    },
    guest_power::{GuestPower, GuestPowerMessage, PowerPress, PowerPressText, power_change_task},
    menu_routing::VirtualizationMenuMessage,
};

#[derive(Debug, Clone)]
pub struct LxcFamily;

pub type LxcContainersGroup = ContainerFamilyGroup<LxcFamily>;
pub type LxcContainersMessage = ContainerFamilyMessage<LxcFamily>;

#[derive(Debug, Clone)]
pub enum LxcMember {
    Listed(LxcContainerListing),
    Detailed(LxcContainer),
}

impl LxcMember {
    fn listing(&self) -> &LxcContainerListing {
        match self {
            LxcMember::Listed(listing) => listing,
            LxcMember::Detailed(container) => &container.listing,
        }
    }
}

fn detailed_entries(container: &LxcContainer) -> Vec<LabeledValue> {
    let memory_entry = match container.memory_in_use {
        ContainerMemoryUse::Measured(memory_in_use) => vec![LabeledValue::new(
            "Memory use",
            approximate_memory_text(memory_in_use),
        )],
        ContainerMemoryUse::Unaccounted => Vec::new(),
    };
    let config_entry = match &container.config_path {
        LxcConfigFile::InLxcPath(config_path) => vec![LabeledValue::new(
            "Config",
            config_path.display().to_string(),
        )],
        LxcConfigFile::OutsideLxcPath => Vec::new(),
    };
    [LabeledValue::new(
        "State",
        container.listing.run_state.label(),
    )]
    .into_iter()
    .chain(memory_entry)
    .chain(
        container
            .configured_addresses
            .iter()
            .map(|configured_address| LabeledValue::new("Address", configured_address.clone())),
    )
    .chain(config_entry)
    .collect()
}

impl ContainerFamily for LxcFamily {
    type Probe = LxcProbeSource;
    type Listings = LxcContainerListingsSource;
    type Detail = LxcContainersSource;
    type Member = LxcMember;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::LxcContainers;
    const DETAIL_TITLE: &'static str = "Container";
    const POWER_PRESSES: &'static [PowerPressText] = &[
        PowerPressText {
            press: PowerPress::SwitchesOff,
            does: "stop the container",
        },
        PowerPressText {
            press: PowerPress::SwitchesOn,
            does: "start the container",
        },
    ];

    fn discovered_glyph() -> IconGlyph {
        Phosphor::Package(Weight::Regular).into()
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(LxcProbeSource).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(LxcContainerListingsSource).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(LxcContainersSource).map(ContainerFamilyMessage::Detail)
    }

    fn receive_probe(
        probe: &mut LatestSourceValue<Self::Probe>,
        outcome: Result<<Self::Probe as Source>::Value, <Self::Probe as Source>::SourceError>,
        clock: Clock,
    ) {
        probe.receive(outcome, clock);
    }

    fn receive_listings(
        listings: &mut LatestSourceValue<Self::Listings>,
        outcome: Result<<Self::Listings as Source>::Value, <Self::Listings as Source>::SourceError>,
        clock: Clock,
    ) {
        listings.receive(outcome, clock);
    }

    fn receive_detail(
        detail: &mut LatestSourceValue<Self::Detail>,
        outcome: Result<<Self::Detail as Source>::Value, <Self::Detail as Source>::SourceError>,
        clock: Clock,
    ) {
        detail.receive(outcome, clock);
    }

    fn running_count(probe: &LxcProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &Vec<LxcContainerListing>,
        detail: &LatestSourceValue<LxcContainersSource>,
    ) -> Vec<LxcMember> {
        match detail.get() {
            Some(detail) if !detail.is_empty() => {
                detail.iter().cloned().map(LxcMember::Detailed).collect()
            }
            Some(_) | None => listings.iter().cloned().map(LxcMember::Listed).collect(),
        }
    }

    fn member_name(member: &LxcMember) -> String {
        member.listing().container_name.clone()
    }

    fn member_look(member: &LxcMember) -> StatusLook {
        member.listing().run_state.into()
    }

    fn member_label(member: &LxcMember) -> MemberLabel {
        MemberLabel::Labeled(match member {
            LxcMember::Detailed(LxcContainer {
                listing:
                    LxcContainerListing {
                        run_state: ContainerRunState::Running,
                        ..
                    },
                memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                ..
            }) => approximate_memory_text(*memory_in_use),
            LxcMember::Listed(_) | LxcMember::Detailed(_) => {
                member.listing().run_state.label().to_owned()
            }
        })
    }

    fn member_reading(member: &LxcMember) -> MemberReading {
        match member {
            LxcMember::Listed(_) => MemberReading::Listed,
            LxcMember::Detailed(_) => MemberReading::Detailed,
        }
    }

    fn member_entries(member: &LxcMember, _clock: Clock) -> Vec<LabeledValue> {
        match member {
            LxcMember::Listed(listing) => {
                vec![LabeledValue::new("State", listing.run_state.label())]
            }
            LxcMember::Detailed(container) => detailed_entries(container),
        }
    }

    fn member_power(member: &LxcMember) -> GuestPower<String> {
        let listing = member.listing();
        match listing.run_state {
            ContainerRunState::Running => GuestPower::SwitchedOn(listing.container_name.clone()),
            ContainerRunState::Stopped => GuestPower::SwitchedOff(listing.container_name.clone()),
        }
    }

    async fn stop(container_name: String) -> Result<(), GuestPowerError> {
        change_lxc_container(&container_name, RunChange::Stop).await
    }

    fn start(container_name: String) -> NodeAction<ChildEvent<GuestPowerMessage>> {
        NodeAction::Run(power_change_task(
            async move { change_lxc_container(&container_name, RunChange::Start).await },
            |refusal| ChildEvent::Node(GuestPowerMessage::PowerRefused(refusal)),
        ))
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<LxcFamily>>>
    for VirtualizationMenuMessage
{
    fn from(
        keyed: KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<LxcFamily>>,
    ) -> Self {
        VirtualizationMenuMessage::LxcContainers(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for ContainerFamilyMessage<LxcFamily> {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::LxcContainers(message) => Ok(message),
            other => Err(other),
        }
    }
}
