use std::future::{Future, ready};

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_commands::{
    apptainer_containers::stop_apptainer_container, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    apptainer_containers::{
        ApptainerContainer, ApptainerContainerListing, ApptainerImage, ApptainerProbe,
        ContainedCommand, ContainerOwner,
    },
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::ContainerRunState,
};
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        process_usage_cells::{approximate_memory_text, uptime_entry},
    },
    panel_menus::virtualization_menu::container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyInteraction, ContainerFamilyMessage,
        FamilyIndicator, RowPower,
    },
};

pub struct ApptainerContainerListingIndicator<'view> {
    listing: &'view ApptainerContainerListing,
}

impl<'view> ApptainerContainerListingIndicator<'view> {
    fn indicator(self) -> GroupIndicator<'view> {
        let name = format!(
            "{} pid {}",
            self.listing.container_name, self.listing.runtime_pid
        );
        GroupIndicator::glyph_only(
            name,
            Phosphor::Flask(Weight::Regular).into(),
            ContainerRunState::Running.into(),
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(ContainerRunState::Running.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(|_| {
            vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new(
                    "State",
                    ContainerRunState::Running.label(),
                )]),
            )]
        }))
    }
}

pub struct ApptainerContainerIndicator<'view> {
    container: &'view ApptainerContainer,
}

impl<'view> ApptainerContainerIndicator<'view> {
    fn indicator(self) -> GroupIndicator<'view> {
        let container = self.container;
        let name = format!(
            "{} pid {}",
            container.listing.container_name, container.listing.runtime_pid
        );
        GroupIndicator::glyph_only(
            name,
            Phosphor::Flask(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(approximate_memory_text(container.memory_in_use)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |clock| Self::hover_card(container, clock)))
    }

    fn hover_card(container: &ApptainerContainer, clock: Clock) -> Vec<Section> {
        let mut detail_entries = Vec::new();
        if let ApptainerImage::LoopMounted(image_file) = &container.image_file {
            detail_entries.push(LabeledValue::new("Image", image_file.display().to_string()));
        }
        if let ContainedCommand::Running(running_command) = &container.running_command {
            detail_entries.push(LabeledValue::new("Running", running_command.clone()));
        }
        detail_entries.push(LabeledValue::new(
            "Memory use",
            approximate_memory_text(container.memory_in_use),
        ));
        detail_entries.extend(uptime_entry(clock, container.started_at));
        detail_entries.extend([
            LabeledValue::new(
                "Owner",
                match &container.owner {
                    ContainerOwner::Account(account_name) => account_name.clone(),
                    ContainerOwner::UnnamedUid(owner_uid) => owner_uid.to_string(),
                },
            ),
            LabeledValue::new("Runtime", container.runtime_title.clone()),
            LabeledValue::new("PID", container.listing.runtime_pid.to_string()),
        ]);
        vec![Section::new("Instance", dictionary_table(detail_entries))]
    }
}

#[derive(Debug, Clone)]
pub struct ApptainerFamily;

pub type ApptainerContainersGroup = ContainerFamilyGroup<ApptainerFamily>;
pub type ApptainerContainersMessage = ContainerFamilyMessage<ApptainerFamily>;
pub type ApptainerContainersInteraction = ContainerFamilyInteraction<ApptainerFamily>;

impl ContainerFamily for ApptainerFamily {
    type Probe = ApptainerProbe;
    type Listings = FamilyListings<ApptainerContainerListing>;
    type Detail = FamilyDetails<ApptainerContainer>;
    type PowerRequest = i32;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::ApptainerContainers;
    const STOP_HINT: &'static str = "stop the container";
    const GROUP_NAME: &'static str = "Apptainer containers";

    fn group_glyph() -> IconGlyph {
        Phosphor::Flask(Weight::Regular).into()
    }

    fn running_count(probe: &ApptainerProbe) -> usize {
        probe.running_count
    }

    fn listing_indicators(
        listings: &FamilyListings<ApptainerContainerListing>,
    ) -> Vec<FamilyIndicator<'_, Self>> {
        listings
            .listings
            .iter()
            .map(|listing| FamilyIndicator {
                indicator: ApptainerContainerListingIndicator { listing }.indicator(),
                power: RowPower::Stoppable(listing.runtime_pid),
            })
            .collect()
    }

    fn detail_indicators(
        detail: &FamilyDetails<ApptainerContainer>,
    ) -> Vec<FamilyIndicator<'_, Self>> {
        detail
            .details
            .iter()
            .map(|container| FamilyIndicator {
                indicator: ApptainerContainerIndicator { container }.indicator(),
                power: RowPower::Stoppable(container.listing.runtime_pid),
            })
            .collect()
    }

    fn stop(
        runtime_pid: i32,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static {
        ready(stop_apptainer_container(runtime_pid))
    }
}
