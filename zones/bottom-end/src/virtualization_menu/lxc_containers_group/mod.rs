use std::sync::Arc;

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::process_usage_cells::approximate_memory_text;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{polled_subscription, pushed_subscription},
        clock::Clock,
    },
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
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::{
    lxc_containers::change_lxc_container, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    Source,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::{ContainerRunState, RunChange},
    container_runtime_facts::ContainerMemoryUse,
    lxc_containers::{LxcConfigFile, LxcContainer, LxcContainerListing, LxcProbe},
};

use crate::virtualization_menu::{
    container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel,
    },
    row_power::{PowerHints, RowPower},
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

fn detailed_sections<Detail: Source>(
    detail: &LatestSourceValue<Detail>,
    container: &LxcContainer,
) -> Vec<Section> {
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
    let detail_entries = [LabeledValue::new(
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
    .chain(config_entry);
    vec![detail.titled_section("Container", |_| {
        SectionBody::from(dictionary_table(detail_entries))
    })]
}

impl ContainerFamily for LxcFamily {
    type Probe = LxcProbe;
    type Listings = FamilyListings<LxcContainerListing>;
    type Detail = FamilyDetails<LxcContainer>;
    type Member = LxcMember;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::LxcContainers;
    const POWER_HINTS: PowerHints = PowerHints {
        stopping: "stop the container",
        starting: "start the container",
    };

    fn group_glyph() -> IconGlyph {
        Phosphor::Package(Weight::Regular).into()
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        pushed_subscription::<Self::Probe>(()).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        polled_subscription::<Self::Listings>(()).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        polled_subscription::<Self::Detail>(()).map(ContainerFamilyMessage::Detail)
    }

    fn receive_probe(
        probe: &mut LatestSourceValue<Self::Probe>,
        outcome: Result<Arc<Self::Probe>, <Self::Probe as Source>::SourceError>,
        _clock: Clock,
    ) {
        probe.receive_pushed(outcome);
    }

    fn receive_listings(
        listings: &mut LatestSourceValue<Self::Listings>,
        outcome: Result<Arc<Self::Listings>, <Self::Listings as Source>::SourceError>,
        clock: Clock,
    ) {
        listings.receive_polled(outcome, clock);
    }

    fn receive_detail(
        detail: &mut LatestSourceValue<Self::Detail>,
        outcome: Result<Arc<Self::Detail>, <Self::Detail as Source>::SourceError>,
        clock: Clock,
    ) {
        detail.receive_polled(outcome, clock);
    }

    fn running_count(probe: &LxcProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &FamilyListings<LxcContainerListing>,
        detail: &LatestSourceValue<FamilyDetails<LxcContainer>>,
    ) -> Vec<LxcMember> {
        match detail.get() {
            Some(detail) if !detail.details.is_empty() => detail
                .details
                .iter()
                .cloned()
                .map(LxcMember::Detailed)
                .collect(),
            Some(_) | None => listings
                .listings
                .iter()
                .cloned()
                .map(LxcMember::Listed)
                .collect(),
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

    fn member_sections(
        member: &LxcMember,
        listings: &LatestSourceValue<Self::Listings>,
        detail: &LatestSourceValue<Self::Detail>,
        _clock: Clock,
    ) -> Vec<Section> {
        match member {
            LxcMember::Listed(listing) => vec![listings.titled_section("Status", |_| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "State",
                    listing.run_state.label(),
                )]))
            })],
            LxcMember::Detailed(container) => detailed_sections(detail, container),
        }
    }

    fn member_power(member: &LxcMember) -> RowPower<String> {
        let listing = member.listing();
        match listing.run_state {
            ContainerRunState::Running => RowPower::SwitchedOn(listing.container_name.clone()),
            ContainerRunState::Stopped => RowPower::SwitchedOff(listing.container_name.clone()),
        }
    }

    async fn stop(container_name: String) -> Result<(), GuestPowerError> {
        change_lxc_container(&container_name, RunChange::Stop).await
    }

    async fn start(container_name: String) -> Result<(), GuestPowerError> {
        change_lxc_container(&container_name, RunChange::Start).await
    }
}
