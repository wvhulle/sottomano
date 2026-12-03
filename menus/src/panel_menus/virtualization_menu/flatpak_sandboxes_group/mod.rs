use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::indicator_state::{Activity, IndicatorState},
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
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        process_usage_cells::approximate_memory_text,
    },
    panel_menus::virtualization_menu::container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyInteraction, ContainerFamilyMessage,
        FamilyIndicator, RowPower,
    },
};

fn sandbox_icon() -> IconGlyph {
    IconGlyph::SimpleIcon(SimpleIcon::Flatpak)
}

pub struct FlatpakSandboxListingIndicator<'view> {
    listing: &'view FlatpakSandboxListing,
}

impl<'view> FlatpakSandboxListingIndicator<'view> {
    fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            format!(
                "{} {}",
                self.listing.application_id, self.listing.instance_id
            ),
            sandbox_icon(),
            ContainerRunState::Running.into(),
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(ContainerRunState::Running.label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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

impl<'view> FlatpakSandboxIndicator<'view> {
    fn indicator(self) -> GroupIndicator<'view> {
        let label = match self.sandbox.memory_in_use {
            ContainerMemoryUse::Measured(memory_in_use) => {
                ReadoutLabel::Labeled(approximate_memory_text(memory_in_use))
            }
            ContainerMemoryUse::Unaccounted => ReadoutLabel::Unlabeled,
        };
        GroupIndicator::glyph_only(
            format!(
                "{} {}",
                self.sandbox.listing.application_id, self.sandbox.listing.instance_id
            ),
            sandbox_icon(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_readout(IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |card_clock| self.hover_card(card_clock)))
    }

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

    fn listing_indicators(
        listings: &FamilyListings<FlatpakSandboxListing>,
    ) -> Vec<FamilyIndicator<'_, Self>> {
        listings
            .listings
            .iter()
            .map(|listing| FamilyIndicator {
                indicator: FlatpakSandboxListingIndicator { listing }.indicator(),
                power: RowPower::Stoppable(listing.instance_id.clone()),
            })
            .collect()
    }

    fn detail_indicators(detail: &FamilyDetails<FlatpakSandbox>) -> Vec<FamilyIndicator<'_, Self>> {
        detail
            .details
            .iter()
            .map(|sandbox| FamilyIndicator {
                indicator: FlatpakSandboxIndicator { sandbox }.indicator(),
                power: RowPower::Stoppable(sandbox.listing.instance_id.clone()),
            })
            .collect()
    }

    async fn stop(instance_id: String) -> Result<(), GuestPowerError> {
        stop_flatpak_instance(&instance_id).await
    }
}
