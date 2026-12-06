use std::{
    borrow::Cow,
    future::{Future, ready},
};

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
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
    shell_theme::status_look::StatusLook,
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
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, PanelNode},
        process_usage_cells::{approximate_memory_text, uptime_entry},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        virtualization_menu::container_family_group::{
            ContainerFamily, ContainerFamilyGroup, ContainerFamilyInteraction,
            ContainerFamilyMessage, FamilyMember, RowPower,
        },
    },
};

pub struct ApptainerContainerListingIndicator<'view> {
    listing: &'view ApptainerContainerListing,
}

impl ApptainerContainerListingIndicator<'_> {}

pub struct ApptainerContainerIndicator<'view> {
    container: &'view ApptainerContainer,
}

impl ApptainerContainerIndicator<'_> {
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

    fn listing_nodes(listings: &FamilyListings<ApptainerContainerListing>) -> Vec<ErasedNode<'_>> {
        listings
            .listings
            .iter()
            .map(|listing| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    ApptainerContainerListingIndicator { listing },
                    RowPower::Stoppable(listing.runtime_pid),
                ))
                .into()
            })
            .collect()
    }

    fn detail_nodes(detail: &FamilyDetails<ApptainerContainer>) -> Vec<ErasedNode<'_>> {
        detail
            .details
            .iter()
            .map(|container| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    ApptainerContainerIndicator { container },
                    RowPower::Stoppable(container.listing.runtime_pid),
                ))
                .into()
            })
            .collect()
    }

    fn stop(
        runtime_pid: i32,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static {
        ready(stop_apptainer_container(runtime_pid))
    }
}

impl<'model> PanelNode<'model> for ApptainerContainerListingIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let name = format!(
            "{} pid {}",
            self.listing.container_name, self.listing.runtime_pid
        );
        NodeName::Named(Cow::from(name))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Flask(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = ContainerRunState::Running.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([LabeledValue::new(
                "State",
                ContainerRunState::Running.label(),
            )]),
        )]
    }
}

impl<'model> Indicator<'model> for ApptainerContainerListingIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(ContainerRunState::Running.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for ApptainerContainerIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let container = self.container;
        let name = format!(
            "{} pid {}",
            container.listing.container_name, container.listing.runtime_pid
        );
        NodeName::Named(Cow::from(name))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Flask(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        let container = self.container;
        Self::hover_card(container, clock)
    }
}

impl<'model> Indicator<'model> for ApptainerContainerIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let container = self.container;
        IndicatorReadout {
            label: ReadoutLabel::Labeled(approximate_memory_text(container.memory_in_use)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
