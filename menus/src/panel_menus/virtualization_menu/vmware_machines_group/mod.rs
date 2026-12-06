use std::{borrow::Cow, path::PathBuf};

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
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError, vmware_machines::stop_vmware_machine,
};
use sottomano_system_readings::{
    container_family_snapshots::{FamilyDetails, FamilyListings},
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    vmware_machines::{VmwareGuestOs, VmwareMachine, VmwareMachineListing, VmwareMachineProbe},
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

pub struct VmwareMachineListingIndicator<'view> {
    listing: &'view VmwareMachineListing,
}

impl VmwareMachineListingIndicator<'_> {
    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("State", "running"),
                LabeledValue::new("PID", self.listing.pid.to_string()),
            ]),
        )]
    }
}

pub struct VmwareMachineIndicator<'view> {
    machine: &'view VmwareMachine,
}

impl VmwareMachineIndicator<'_> {
    #[must_use]
    pub fn hover_card(&self, clock: Clock) -> Vec<Section> {
        let machine = self.machine;
        let mut detail_entries = vec![LabeledValue::new(
            "Memory use",
            approximate_memory_text(machine.memory_in_use),
        )];
        if let VmwareGuestOs::Declared(guest_os) = &machine.guest_os {
            detail_entries.push(LabeledValue::new("Guest", guest_os.clone()));
        }
        if let GuestMemorySize::Configured(guest_memory) = machine.guest_memory {
            detail_entries.push(LabeledValue::new("Guest memory", guest_memory.to_string()));
        }
        if let GuestCoreCount::Configured(guest_cores) = machine.guest_cores {
            detail_entries.push(LabeledValue::new("Cores", guest_cores.to_string()));
        }
        detail_entries.extend(uptime_entry(clock, machine.started_at));
        detail_entries.extend([
            LabeledValue::new(
                "Configuration",
                machine.listing.configuration_file.display().to_string(),
            ),
            LabeledValue::new("PID", machine.listing.pid.to_string()),
        ]);
        vec![Section::new("Machine", dictionary_table(detail_entries))]
    }
}

#[derive(Debug, Clone)]
pub struct VmwareFamily;

pub type VmwareMachinesGroup = ContainerFamilyGroup<VmwareFamily>;
pub type VmwareMachinesMessage = ContainerFamilyMessage<VmwareFamily>;
pub type VmwareMachinesInteraction = ContainerFamilyInteraction<VmwareFamily>;

impl ContainerFamily for VmwareFamily {
    type Probe = VmwareMachineProbe;
    type Listings = FamilyListings<VmwareMachineListing>;
    type Detail = FamilyDetails<VmwareMachine>;
    type PowerRequest = PathBuf;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::VmwareMachines;
    const STOP_HINT: &'static str = "shut the machine down";
    const GROUP_NAME: &'static str = "VMware machines";

    fn group_glyph() -> IconGlyph {
        Phosphor::Desktop(Weight::Regular).into()
    }

    fn running_count(probe: &VmwareMachineProbe) -> usize {
        probe.running_count
    }

    fn listing_nodes(listings: &FamilyListings<VmwareMachineListing>) -> Vec<ErasedNode<'_>> {
        listings
            .listings
            .iter()
            .map(|listing| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    VmwareMachineListingIndicator { listing },
                    RowPower::Stoppable(listing.configuration_file.clone()),
                ))
                .into()
            })
            .collect()
    }

    fn detail_nodes(detail: &FamilyDetails<VmwareMachine>) -> Vec<ErasedNode<'_>> {
        detail
            .details
            .iter()
            .map(|machine| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    VmwareMachineIndicator { machine },
                    RowPower::Stoppable(machine.listing.configuration_file.clone()),
                ))
                .into()
            })
            .collect()
    }

    async fn stop(configuration_file: PathBuf) -> Result<(), GuestPowerError> {
        stop_vmware_machine(&configuration_file).await
    }
}

impl<'model> PanelNode<'model> for VmwareMachineListingIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.listing.machine_name.clone()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Desktop(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for VmwareMachineListingIndicator<'model> {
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
            label: ReadoutLabel::Labeled("running".to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for VmwareMachineIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(self.machine.listing.machine_name.clone()))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Desktop(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.hover_card(clock)
    }
}

impl<'model> Indicator<'model> for VmwareMachineIndicator<'model> {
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
            label: ReadoutLabel::Labeled(approximate_memory_text(self.machine.memory_in_use)),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
