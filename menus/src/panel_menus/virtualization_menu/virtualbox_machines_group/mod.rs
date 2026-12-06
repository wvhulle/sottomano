use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError,
    virtualbox_machines::{press_virtualbox_power_button, start_virtualbox_machine},
};
use sottomano_system_readings::{
    container_family_snapshots::FamilyDetails,
    container_run_state::ContainerRunState,
    guest_machine_sizing::{GuestCoreCount, GuestMemorySize},
    virtualbox_machines::{
        RegisteredVirtualBoxMachine, VirtualBoxFrontend, VirtualBoxMachine,
        VirtualBoxMachineListing, VirtualBoxMachineListings, VirtualBoxMachineProbe,
        VirtualBoxSettingsFile,
    },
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

pub enum VirtualBoxListedIndicator<'view> {
    Running(&'view VirtualBoxMachineListing),
    Stopped(&'view RegisteredVirtualBoxMachine),
}

impl VirtualBoxListedIndicator<'_> {
    const fn run_state(&self) -> ContainerRunState {
        match self {
            VirtualBoxListedIndicator::Running(_) => ContainerRunState::Running,
            VirtualBoxListedIndicator::Stopped(_) => ContainerRunState::Stopped,
        }
    }
}

impl VirtualBoxListedIndicator<'_> {
    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        let state_entry = LabeledValue::new("State", self.run_state().label());
        let identity_entries = match self {
            VirtualBoxListedIndicator::Running(listing) => vec![
                LabeledValue::new("Machine", listing.machine_reference.clone()),
                LabeledValue::new("PID", listing.pid.to_string()),
            ],
            VirtualBoxListedIndicator::Stopped(machine) => {
                vec![LabeledValue::new("UUID", machine.machine_uuid.clone())]
            }
        };
        vec![Section::new(
            "Status",
            dictionary_table([state_entry].into_iter().chain(identity_entries)),
        )]
    }
}

pub struct VirtualBoxMachineIndicator<'view> {
    machine: &'view VirtualBoxMachine,
}

impl VirtualBoxMachineIndicator<'_> {
    #[must_use]
    pub fn hover_card(&self, clock: Clock) -> Vec<Section> {
        let machine = self.machine;
        let mut detail_entries = vec![
            LabeledValue::new(
                "Window",
                match machine.frontend {
                    VirtualBoxFrontend::Headless => "headless",
                    VirtualBoxFrontend::Windowed => "own window",
                },
            ),
            LabeledValue::new("Memory use", approximate_memory_text(machine.memory_in_use)),
        ];
        if let GuestMemorySize::Configured(guest_memory) = machine.guest_memory {
            detail_entries.push(LabeledValue::new("Guest memory", guest_memory.to_string()));
        }
        if let GuestCoreCount::Configured(guest_cores) = machine.guest_cores {
            detail_entries.push(LabeledValue::new("Cores", guest_cores.to_string()));
        }
        detail_entries.extend(uptime_entry(clock, machine.started_at));
        if let VirtualBoxSettingsFile::Found(settings_file) = &machine.settings_file {
            detail_entries.push(LabeledValue::new(
                "Settings",
                settings_file.display().to_string(),
            ));
        }
        detail_entries.extend([
            LabeledValue::new("Machine", machine.listing.machine_reference.clone()),
            LabeledValue::new("PID", machine.listing.pid.to_string()),
        ]);
        vec![Section::new("Machine", dictionary_table(detail_entries))]
    }
}

#[derive(Debug, Clone)]
pub struct VirtualBoxFamily;

pub type VirtualBoxMachinesGroup = ContainerFamilyGroup<VirtualBoxFamily>;
pub type VirtualBoxMachinesMessage = ContainerFamilyMessage<VirtualBoxFamily>;
pub type VirtualBoxMachinesInteraction = ContainerFamilyInteraction<VirtualBoxFamily>;

impl ContainerFamily for VirtualBoxFamily {
    type Probe = VirtualBoxMachineProbe;
    type Listings = VirtualBoxMachineListings;
    type Detail = FamilyDetails<VirtualBoxMachine>;
    type PowerRequest = String;

    const FAMILY: IndicatorGroupFamily = IndicatorGroupFamily::VirtualBoxMachines;
    const STOP_HINT: &'static str = "press the guest's power button";
    const START_HINT: &'static str = "start the machine";
    const GROUP_NAME: &'static str = "VirtualBox machines";

    fn group_glyph() -> IconGlyph {
        IconGlyph::SimpleIcon(SimpleIcon::VirtualBox)
    }

    fn running_count(probe: &VirtualBoxMachineProbe) -> usize {
        probe.running_count
    }

    fn listing_nodes(listings: &VirtualBoxMachineListings) -> Vec<ErasedNode<'_>> {
        listings
            .listings
            .iter()
            .map(|listing| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    VirtualBoxListedIndicator::Running(listing),
                    RowPower::SwitchedOn(listing.machine_reference.clone()),
                ))
                .into()
            })
            .collect()
    }

    fn detail_nodes(detail: &FamilyDetails<VirtualBoxMachine>) -> Vec<ErasedNode<'_>> {
        detail
            .details
            .iter()
            .map(|machine| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    VirtualBoxMachineIndicator { machine },
                    RowPower::SwitchedOn(machine.listing.machine_reference.clone()),
                ))
                .into()
            })
            .collect()
    }

    fn stopped_nodes(listings: &VirtualBoxMachineListings) -> Vec<ErasedNode<'_>> {
        listings
            .stopped_machines
            .iter()
            .map(|machine| {
                ErasedIndicator(FamilyMember::<Self, _>::new(
                    VirtualBoxListedIndicator::Stopped(machine),
                    RowPower::SwitchedOff(machine.machine_uuid.clone()),
                ))
                .into()
            })
            .collect()
    }

    async fn stop(machine_reference: String) -> Result<(), GuestPowerError> {
        press_virtualbox_power_button(&machine_reference).await
    }

    async fn start(machine_uuid: String) -> Result<(), GuestPowerError> {
        start_virtualbox_machine(&machine_uuid).await
    }
}

impl<'model> PanelNode<'model> for VirtualBoxListedIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let name = match &self {
            VirtualBoxListedIndicator::Running(listing) => {
                format!("{} pid {}", listing.machine_name, listing.pid)
            }
            VirtualBoxListedIndicator::Stopped(machine) => {
                format!("{} {}", machine.machine_name, machine.machine_uuid)
            }
        };
        NodeName::Named(Cow::from(name))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = IconGlyph::SimpleIcon(SimpleIcon::VirtualBox);
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.run_state().into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for VirtualBoxListedIndicator<'model> {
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
            label: ReadoutLabel::Labeled(self.run_state().label().to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for VirtualBoxMachineIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let name = format!(
            "{} pid {}",
            self.machine.listing.machine_name, self.machine.listing.pid
        );
        NodeName::Named(Cow::from(name))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = IconGlyph::SimpleIcon(SimpleIcon::VirtualBox);
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.hover_card(clock)
    }
}

impl<'model> Indicator<'model> for VirtualBoxMachineIndicator<'model> {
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
