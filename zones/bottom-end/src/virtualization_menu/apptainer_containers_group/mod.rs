use std::{
    future::{Future, ready},
    sync::Arc,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::process_usage_cells::{
    approximate_memory_text, uptime_entry,
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::IndicatorGroupFamily,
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
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel,
    },
    row_power::{PowerHints, RowPower},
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

fn detailed_sections<Detail: Source>(
    detail: &LatestSourceValue<Detail>,
    container: &ApptainerContainer,
    clock: Clock,
) -> Vec<Section> {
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
    let detail_entries = image_entry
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
        ]);
    vec![detail.titled_section("Instance", |_| {
        SectionBody::from(dictionary_table(detail_entries))
    })]
}

impl ContainerFamily for ApptainerFamily {
    type Probe = ApptainerProbeSource;
    type Listings = ApptainerContainerListingsSource;
    type Detail = ApptainerContainersSource;
    type Member = ApptainerMember;
    type PowerRequest = ProcessId;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::ApptainerContainers;
    const POWER_HINTS: PowerHints = PowerHints {
        stopping: "stop the container",
        starting: "start",
    };

    fn group_glyph() -> IconGlyph {
        Phosphor::Flask(Weight::Regular).into()
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        polled_subscription(ApptainerProbeSource).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        polled_subscription(ApptainerContainerListingsSource).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        polled_subscription(ApptainerContainersSource).map(ContainerFamilyMessage::Detail)
    }

    fn receive_probe(
        probe: &mut LatestSourceValue<Self::Probe>,
        outcome: Result<Arc<<Self::Probe as Source>::Value>, <Self::Probe as Source>::SourceError>,
        clock: Clock,
    ) {
        probe.receive_polled(outcome, clock);
    }

    fn receive_listings(
        listings: &mut LatestSourceValue<Self::Listings>,
        outcome: Result<
            Arc<<Self::Listings as Source>::Value>,
            <Self::Listings as Source>::SourceError,
        >,
        clock: Clock,
    ) {
        listings.receive_polled(outcome, clock);
    }

    fn receive_detail(
        detail: &mut LatestSourceValue<Self::Detail>,
        outcome: Result<
            Arc<<Self::Detail as Source>::Value>,
            <Self::Detail as Source>::SourceError,
        >,
        clock: Clock,
    ) {
        detail.receive_polled(outcome, clock);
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

    fn member_sections(
        member: &ApptainerMember,
        listings: &LatestSourceValue<Self::Listings>,
        detail: &LatestSourceValue<Self::Detail>,
        clock: Clock,
    ) -> Vec<Section> {
        match member {
            ApptainerMember::Listed(_) => vec![listings.titled_section("Status", |_| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "State",
                    ContainerRunState::Running.label(),
                )]))
            })],
            ApptainerMember::Detailed(container) => detailed_sections(detail, container, clock),
        }
    }

    fn member_power(member: &ApptainerMember) -> RowPower<ProcessId> {
        RowPower::Stoppable(member.listing().runtime_pid)
    }

    fn stop(
        runtime_pid: ProcessId,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static {
        ready(stop_apptainer_container(runtime_pid))
    }
}
