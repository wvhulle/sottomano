use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::KeyedGroupMessage, process_usage_cells::approximate_memory_text,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::VirtualizationGroupKey,
};
use sottomano_system_commands::{
    flatpak_sandboxes::stop_flatpak_instance, sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::{
    Source,
    container_run_state::ContainerRunState,
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    flatpak_sandboxes::{
        FlatpakBranch, FlatpakProbe, FlatpakProbeSource, FlatpakRuntime, FlatpakSandbox,
        FlatpakSandboxListing, FlatpakSandboxListingsSource, FlatpakSandboxesSource,
    },
};

use crate::virtualization_menu::{
    container_family_group::{
        ContainerFamily, ContainerFamilyGroup, ContainerFamilyMessage, MemberLabel, MemberReading,
    },
    guest_power::{GuestPower, PowerPress, PowerPressText},
    menu_routing::VirtualizationMenuMessage,
};

#[derive(Debug, Clone)]
pub struct FlatpakFamily;

pub type FlatpakSandboxesGroup = ContainerFamilyGroup<FlatpakFamily>;
pub type FlatpakSandboxesMessage = ContainerFamilyMessage<FlatpakFamily>;

#[derive(Debug, Clone)]
pub enum FlatpakMember {
    Listed(FlatpakSandboxListing),
    Detailed(FlatpakSandbox),
}

impl FlatpakMember {
    fn listing(&self) -> &FlatpakSandboxListing {
        match self {
            FlatpakMember::Listed(listing) => listing,
            FlatpakMember::Detailed(sandbox) => &sandbox.listing,
        }
    }
}

fn detailed_entries(sandbox: &FlatpakSandbox, clock: Clock) -> Vec<LabeledValue> {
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
                application = %sandbox.listing.application_id,
                error = %clock_skew,
                "flatpak sandbox start time lies ahead"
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
    detail_entries
}

impl ContainerFamily for FlatpakFamily {
    type Probe = FlatpakProbeSource;
    type Listings = FlatpakSandboxListingsSource;
    type Detail = FlatpakSandboxesSource;
    type Member = FlatpakMember;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::FlatpakSandboxes;
    const DETAIL_TITLE: &'static str = "Sandbox";
    const POWER_PRESSES: &'static [PowerPressText] = &[PowerPressText {
        press: PowerPress::Stops,
        does: "quit the app",
    }];

    fn discovered_glyph() -> IconGlyph {
        IconGlyph::SimpleIcon(SimpleIcon::Flatpak)
    }

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(FlatpakProbeSource).map(ContainerFamilyMessage::Probe)
    }

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(FlatpakSandboxListingsSource).map(ContainerFamilyMessage::Listings)
    }

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>> {
        source_subscription(FlatpakSandboxesSource).map(ContainerFamilyMessage::Detail)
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

    fn running_count(probe: &FlatpakProbe) -> usize {
        probe.running_count
    }

    fn members(
        listings: &Vec<FlatpakSandboxListing>,
        detail: &LatestSourceValue<FlatpakSandboxesSource>,
    ) -> Vec<FlatpakMember> {
        match detail.get() {
            Some(detail) if !detail.is_empty() => detail
                .iter()
                .cloned()
                .map(FlatpakMember::Detailed)
                .collect(),
            Some(_) | None => listings
                .iter()
                .cloned()
                .map(FlatpakMember::Listed)
                .collect(),
        }
    }

    fn member_name(member: &FlatpakMember) -> String {
        let listing = member.listing();
        format!("{} {}", listing.application_id, listing.instance_id)
    }

    fn member_label(member: &FlatpakMember) -> MemberLabel {
        match member {
            FlatpakMember::Listed(_) => {
                MemberLabel::Labeled(ContainerRunState::Running.label().to_owned())
            }
            FlatpakMember::Detailed(FlatpakSandbox {
                memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                ..
            }) => MemberLabel::Labeled(approximate_memory_text(*memory_in_use)),
            FlatpakMember::Detailed(_) => MemberLabel::Unlabeled,
        }
    }

    fn member_reading(member: &FlatpakMember) -> MemberReading {
        match member {
            FlatpakMember::Listed(_) => MemberReading::Listed,
            FlatpakMember::Detailed(_) => MemberReading::Detailed,
        }
    }

    fn member_entries(member: &FlatpakMember, clock: Clock) -> Vec<LabeledValue> {
        match member {
            FlatpakMember::Listed(listing) => vec![
                LabeledValue::new("App", listing.application_id.clone()),
                LabeledValue::new("State", ContainerRunState::Running.label()),
            ],
            FlatpakMember::Detailed(sandbox) => detailed_entries(sandbox, clock),
        }
    }

    fn member_power(member: &FlatpakMember) -> GuestPower<String> {
        GuestPower::Stoppable(member.listing().instance_id.clone())
    }

    async fn stop(instance_id: String) -> Result<(), GuestPowerError> {
        stop_flatpak_instance(&instance_id).await
    }
}

impl From<KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<FlatpakFamily>>>
    for VirtualizationMenuMessage
{
    fn from(
        keyed: KeyedGroupMessage<VirtualizationGroupKey, ContainerFamilyMessage<FlatpakFamily>>,
    ) -> Self {
        VirtualizationMenuMessage::FlatpakSandboxes(keyed.message)
    }
}

impl TryFrom<VirtualizationMenuMessage> for ContainerFamilyMessage<FlatpakFamily> {
    type Error = VirtualizationMenuMessage;

    fn try_from(message: VirtualizationMenuMessage) -> Result<Self, VirtualizationMenuMessage> {
        match message {
            VirtualizationMenuMessage::FlatpakSandboxes(message) => Ok(message),
            other => Err(other),
        }
    }
}
