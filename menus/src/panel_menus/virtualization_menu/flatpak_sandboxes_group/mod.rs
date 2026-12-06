use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::{
    flatpak_sandboxes::stop_flatpak_instance, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::ContainerRunState,
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    flatpak_sandboxes::{
        FlatpakBranch, FlatpakProbe, FlatpakRuntime, FlatpakSandbox, FlatpakSandboxListing,
    },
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

fn sandbox_icon() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Flatpak)
}

pub struct FlatpakSandboxListingIndicator<'view> {
    listing: &'view FlatpakSandboxListing,
}

impl FlatpakSandboxListingIndicator<'_> {
    fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("App", self.listing.application_id.clone()),
                LabeledValue::new("State", ContainerRunState::Running.label()),
            ]),
        )]
    }
}

pub struct FlatpakSandboxIndicator<'view> {
    sandbox: &'view FlatpakSandbox,
}

impl FlatpakSandboxIndicator<'_> {
    fn hover_card(&self, clock: Clock) -> Vec<Section> {
        let sandbox = self.sandbox;
        let mut detail_entries = vec![LabeledValue::new(
            "App",
            sandbox.listing.application_id.clone(),
        )];
        if let ContainerMemoryUse::Measured(memory_in_use) = sandbox.memory_in_use {
            detail_entries.push(LabeledValue::new(
                "Memory use",
                approximate_memory_text(memory_in_use),
            ));
        }
        if let ContainerStartTime::StartedAt(started_at) = sandbox.started_at {
            match clock.wall.duration_since(started_at) {
                Ok(uptime) => {
                    detail_entries.push(LabeledValue::new("Uptime", ValueCell::duration(uptime)));
                }
                Err(clock_skew) => tracing::debug!(
                    "flatpak sandboxes: start time of {} lies ahead: {clock_skew}",
                    sandbox.listing.application_id
                ),
            }
        }
        if let FlatpakRuntime::Reference(runtime_reference) = &sandbox.runtime_reference {
            detail_entries.push(LabeledValue::new("Runtime", runtime_reference.clone()));
        }
        if let FlatpakBranch::Named(branch) = &sandbox.branch {
            detail_entries.push(LabeledValue::new("Branch", branch.clone()));
        }
        detail_entries.extend([
            LabeledValue::new("Instance", sandbox.listing.instance_id.clone()),
            LabeledValue::new("Sandbox PID", sandbox.sandbox_pid.to_string()),
        ]);
        vec![Section::new("Sandbox", dictionary_table(detail_entries))]
    }
}

#[derive(Debug, Clone)]
pub struct FlatpakFamily;

pub type FlatpakSandboxesGroup = ContainerFamilyGroup<FlatpakFamily>;
pub type FlatpakSandboxesMessage = ContainerFamilyMessage<FlatpakFamily>;
pub type FlatpakSandboxesInteraction = ContainerFamilyInteraction<FlatpakFamily>;

impl ContainerFamily for FlatpakFamily {
    type Probe = FlatpakProbe;
    type Listings = FamilyListings<FlatpakSandboxListing>;
    type Detail = FamilyDetails<FlatpakSandbox>;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::FlatpakSandboxes;
    const STOP_HINT: &'static str = "quit the app";
    const GROUP_NAME: &'static str = "Flatpak apps";

    fn group_glyph() -> IconGlyph {
        sandbox_icon()
    }

    fn running_count(probe: &FlatpakProbe) -> usize {
        probe.running_count
    }

    fn listing_nodes(listings: &FamilyListings<FlatpakSandboxListing>) -> Vec<ErasedNode<'_>> {
        listings
            .listings
            .iter()
            .map(|listing| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    FlatpakSandboxListingIndicator { listing },
                    RowPower::Stoppable(listing.instance_id.clone()),
                ))
                .into()
            })
            .collect()
    }

    fn detail_nodes(detail: &FamilyDetails<FlatpakSandbox>) -> Vec<ErasedNode<'_>> {
        detail
            .details
            .iter()
            .map(|sandbox| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    FlatpakSandboxIndicator { sandbox },
                    RowPower::Stoppable(sandbox.listing.instance_id.clone()),
                ))
                .into()
            })
            .collect()
    }

    async fn stop(instance_id: String) -> Result<(), GuestPowerError> {
        stop_flatpak_instance(&instance_id).await
    }
}

impl<'model> PanelNode<'model> for FlatpakSandboxListingIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(format!(
            "{} {}",
            self.listing.application_id, self.listing.instance_id
        )))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = sandbox_icon();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = ContainerRunState::Running.into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for FlatpakSandboxListingIndicator<'model> {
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

impl<'model> PanelNode<'model> for FlatpakSandboxIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(format!(
            "{} {}",
            self.sandbox.listing.application_id, self.sandbox.listing.instance_id
        )))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = sandbox_icon();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.hover_card(clock)
    }
}

impl<'model> Indicator<'model> for FlatpakSandboxIndicator<'model> {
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
        let label = match self.sandbox.memory_in_use {
            ContainerMemoryUse::Measured(memory_in_use) => {
                ReadoutLabel::Labeled(approximate_memory_text(memory_in_use))
            }
            ContainerMemoryUse::Unaccounted => ReadoutLabel::Unlabeled,
        };
        IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
