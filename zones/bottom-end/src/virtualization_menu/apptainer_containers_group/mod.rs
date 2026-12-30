use std::future::{Future, ready};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::KeyedGroupMessage,
    process_usage_cells::{approximate_memory_text, uptime_entry},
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
};
use sottomano_system_commands::{
    apptainer_containers::stop_apptainer_container, sink_write_errors::GuestPowerError,
};
use sottomano_system_ids::ProcessId;
use sottomano_system_readings::{
    Source,
    apptainer_containers::{
        ApptainerContainer, ApptainerContainerListing, ApptainerContainerListingsSource,
        ApptainerContainersSource, ApptainerImage, ApptainerProbe, ApptainerProbeSource,
        ContainedCommand, ContainerOwner,
    },
    container_run_state::ContainerRunState,
};

use crate::virtualization_menu::{
    container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel, MemberReading,
    },
    guest_power::{GuestPower, PowerPress, PowerPressText},
    menu_routing::VirtualizationMenuMessage,
};

#[derive(Debug, Clone)]
pub struct ApptainerFamily;

pub type ApptainerContainersGroup = ContainerFamilyGroup<ApptainerFamily>;
pub type ApptainerContainersMessage = ContainerFamilyMessage<ApptainerFamily>;

#[derive(Debug, Clone)]
pub enum ApptainerMember {
    Listed(ApptainerContainerListing),
    Detailed(ApptainerContainer),
}

impl ApptainerMember {
    fn listing(&self) -> &ApptainerContainerListing {
        match self {
            ApptainerMember::Listed(listing) => listing,
            ApptainerMember::Detailed(container) => &container.listing,
        }
    }
}

fn detailed_entries(container: &ApptainerContainer, clock: Clock) -> Vec<LabeledValue> {
    let image_entry = match &container.image_file {
        ApptainerImage::LoopMounted(image_file) => {
            vec![LabeledValue::new("Image", image_file.display().to_string())]
        }
        ApptainerImage::NotLoopMounted => Vec::new(),
    };
    let command_entry = match &container.running_command {
        ContainedCommand::Running(running_command) => {
            vec![LabeledValue::new("Running", running_command.clone())]
        }
        ContainedCommand::Unobserved => Vec::new(),
    };
    image_entry
        .into_iter()
        .chain(command_entry)
        .chain([LabeledValue::new(
            "Memory use",
            approximate_memory_text(container.memory_in_use),
        )])
        .chain(uptime_entry(clock, container.started_at))
        .chain(match &container.owner {
            ContainerOwner::Account(account_name) => {
                vec![LabeledValue::new("Owner", account_name.clone())]
            }
            ContainerOwner::UnnamedUid(owner_uid) => {
                vec![LabeledValue::new("Owner", owner_uid.to_string())]
            }
            ContainerOwner::Unreadable => Vec::new(),
        })
        .chain([
            LabeledValue::new("Runtime", container.runtime_title.clone()),
            LabeledValue::new("PID", container.listing.runtime_pid.to_string()),
        ])
        .collect()
}

impl ContainerFamily for ApptainerFamily {
    type Probe = ApptainerProbeSource;
    type Listings = ApptainerContainerListingsSource;
    type Detail = ApptainerContainersSource;
    type Member = ApptainerMember;
    type PowerRequest = ProcessId;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::ApptainerContainers;
    const DETAIL_TITLE: &'static str = "Instance";
    const POWER_PRESSES: &'static [PowerPressText] = &[PowerPressText {
        press: PowerPress::Stops,
        does: "stop the container",
    }];

    fn discovered_glyph() -> IconGlyph {
        Phosphor::Flask(Weight::Regular).into()
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(ApptainerProbeSource).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(ApptainerContainerListingsSource).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(ApptainerContainersSource).map(ContainerFamilyMessage::Detail)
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

    fn running_count(probe: &ApptainerProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &Vec<ApptainerContainerListing>,
        detail: &LatestSourceValue<ApptainerContainersSource>,
    ) -> Vec<ApptainerMember> {
        match detail.get() {
            Some(detail) if !detail.is_empty() => detail
                .iter()
                .cloned()
                .map(ApptainerMember::Detailed)
                .collect(),
            Some(_) | None => listings
                .iter()
                .cloned()
                .map(ApptainerMember::Listed)
                .collect(),
        }
    }

    fn member_name(member: &ApptainerMember) -> String {
        let listing = member.listing();
        format!("{} pid {}", listing.container_name, listing.runtime_pid)
    }

    fn member_label(member: &ApptainerMember) -> MemberLabel {
        MemberLabel::Labeled(match member {
            ApptainerMember::Listed(_) => ContainerRunState::Running.label().to_owned(),
            ApptainerMember::Detailed(container) => {
                approximate_memory_text(container.memory_in_use)
            }
        })
    }

    fn member_reading(member: &ApptainerMember) -> MemberReading {
        match member {
            ApptainerMember::Listed(_) => MemberReading::Listed,
            ApptainerMember::Detailed(_) => MemberReading::Detailed,
        }
    }

    fn member_entries(member: &ApptainerMember, clock: Clock) -> Vec<LabeledValue> {
        match member {
            ApptainerMember::Listed(_) => vec![LabeledValue::new(
                "State",
                ContainerRunState::Running.label(),
            )],
            ApptainerMember::Detailed(container) => detailed_entries(container, clock),
        }
    }

    fn member_power(member: &ApptainerMember) -> GuestPower<ProcessId> {
        GuestPower::Stoppable(member.listing().runtime_pid)
    }

    fn stop(
        runtime_pid: ProcessId,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static {
        ready(stop_apptainer_container(runtime_pid))
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<ApptainerFamily>>>
    for VirtualizationMenuMessage
{
    fn from(
        keyed: KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<ApptainerFamily>>,
    ) -> Self {
        VirtualizationMenuMessage::ApptainerContainers(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for ContainerFamilyMessage<ApptainerFamily> {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::ApptainerContainers(message) => Ok(message),
            other => Err(other),
        }
    }
}
