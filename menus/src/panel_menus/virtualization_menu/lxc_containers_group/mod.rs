use std::borrow::Cow;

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
    lxc_containers::change_lxc_container, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::{ContainerRunState, RunChange},
    container_runtime_facts::ContainerMemoryUse,
    lxc_containers::{LxcConfigFile, LxcContainer, LxcContainerListing, LxcProbe},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, PanelNode},
        process_usage_cells::approximate_memory_text,
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        virtualization_menu::container_family_group::{
            ContainerFamily, ContainerFamilyGroup, ContainerFamilyInteraction,
            ContainerFamilyMessage, FamilyMember, RowPower,
        },
    },
};

pub struct LxcContainerListingIndicator<'view> {
    listing: &'view LxcContainerListing,
}

impl LxcContainerListingIndicator<'_> {}

pub struct LxcContainerIndicator<'view> {
    container: &'view LxcContainer,
}

impl LxcContainerIndicator<'_> {
    fn hover_card(container: &LxcContainer) -> Vec<Section> {
        let mut detail_entries = vec![LabeledValue::new(
            "State",
            container.listing.run_state.label(),
        )];
        if let ContainerMemoryUse::Measured(memory_in_use) = container.memory_in_use {
            detail_entries.push(LabeledValue::new(
                "Memory use",
                approximate_memory_text(memory_in_use),
            ));
        }
        detail_entries.extend(
            container
                .configured_addresses
                .iter()
                .map(|configured_address| LabeledValue::new("Address", configured_address.clone())),
        );
        if let LxcConfigFile::InLxcPath(config_path) = &container.config_path {
            detail_entries.push(LabeledValue::new(
                "Config",
                config_path.display().to_string(),
            ));
        }
        vec![Section::new("Container", dictionary_table(detail_entries))]
    }
}

#[derive(Debug, Clone)]
pub struct LxcFamily;

pub type LxcContainersGroup = ContainerFamilyGroup<LxcFamily>;
pub type LxcContainersMessage = ContainerFamilyMessage<LxcFamily>;
pub type LxcContainersInteraction = ContainerFamilyInteraction<LxcFamily>;

impl ContainerFamily for LxcFamily {
    type Probe = LxcProbe;
    type Listings = FamilyListings<LxcContainerListing>;
    type Detail = FamilyDetails<LxcContainer>;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::LxcContainers;
    const STOP_HINT: &'static str = "stop the container";
    const START_HINT: &'static str = "start the container";
    const GROUP_NAME: &'static str = "LXC containers";

    fn group_glyph() -> IconGlyph {
        Phosphor::Package(Weight::Regular).into()
    }

    fn running_count(probe: &LxcProbe) -> usize {
        probe.running_count
    }

    fn listing_nodes(listings: &FamilyListings<LxcContainerListing>) -> Vec<ErasedNode<'_>> {
        listings
            .listings
            .iter()
            .map(|listing| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    LxcContainerListingIndicator { listing },
                    container_power(listing),
                ))
                .into()
            })
            .collect()
    }

    fn detail_nodes(detail: &FamilyDetails<LxcContainer>) -> Vec<ErasedNode<'_>> {
        detail
            .details
            .iter()
            .map(|container| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    LxcContainerIndicator { container },
                    container_power(&container.listing),
                ))
                .into()
            })
            .collect()
    }

    async fn stop(container_name: String) -> Result<(), GuestPowerError> {
        change_lxc_container(&container_name, RunChange::Stop).await
    }

    async fn start(container_name: String) -> Result<(), GuestPowerError> {
        change_lxc_container(&container_name, RunChange::Start).await
    }
}

fn container_power(listing: &LxcContainerListing) -> RowPower<String> {
    match listing.run_state {
        ContainerRunState::Running => RowPower::SwitchedOn(listing.container_name.clone()),
        ContainerRunState::Stopped => RowPower::SwitchedOff(listing.container_name.clone()),
    }
}

impl<'model> PanelNode<'model> for LxcContainerListingIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let listing = self.listing;
        NodeName::Named(Cow::from(listing.container_name.clone()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let listing = self.listing;
        let status_look: StatusLook = listing.run_state.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let listing = self.listing;
        vec![Section::new(
            "Status",
            dictionary_table([LabeledValue::new("State", listing.run_state.label())]),
        )]
    }
}

impl<'model> Indicator<'model> for LxcContainerListingIndicator<'model> {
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
        let listing = self.listing;
        IndicatorReadout {
            label: ReadoutLabel::Labeled(listing.run_state.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for LxcContainerIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let container = self.container;
        NodeName::Named(Cow::from(container.listing.container_name.clone()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let container = self.container;
        let status_look: StatusLook = container.listing.run_state.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let container = self.container;
        Self::hover_card(container)
    }
}

impl<'model> Indicator<'model> for LxcContainerIndicator<'model> {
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
        let label = match container.listing.run_state {
            ContainerRunState::Stopped => ContainerRunState::Stopped.label().to_owned(),
            ContainerRunState::Running => match container.memory_in_use {
                ContainerMemoryUse::Measured(memory_in_use) => {
                    approximate_memory_text(memory_in_use)
                }
                ContainerMemoryUse::Unaccounted => ContainerRunState::Running.label().to_owned(),
            },
        };
        IndicatorReadout {
            label: ReadoutLabel::Labeled(label),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
