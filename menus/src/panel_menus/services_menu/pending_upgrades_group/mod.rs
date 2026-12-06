use iced::{Subscription, Task};
use sottomano_surfaces::{
    glyph_icons::phosphor::Weight,
    hover_cards::hover_card_body::dictionary_table,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};

use self::firmware_upgrades::FirmwareUpgrades;
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
    panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode},
};

mod firmware_upgrades;

use sottomano_surfaces::{
    background_runtime::{
        background_work::snapshot_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::phosphor::Phosphor,
    hover_cards::{hover_card_body::Section, value_cells::LabeledValue},
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotDelivery, host_machine_identity::fwupd_firmware_upgrades::FirmwareUpgrade,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

#[derive(Default)]
pub struct PendingUpgradesGroup {
    firmware: SubscribedSnapshot<Vec<FirmwareUpgrade>>,
}

#[derive(Debug)]
pub enum PendingUpgradesMessage {
    Firmware(SnapshotDelivery<Vec<FirmwareUpgrade>>),
}

#[derive(Debug, Clone)]
pub enum PendingUpgradesInteraction {
    OpenTerminal(TerminalCommand),
}

impl PendingUpgradesGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<PendingUpgradesMessage> {
        snapshot_subscription::<Vec<FirmwareUpgrade>>(buses.clone())
            .map(PendingUpgradesMessage::Firmware)
    }

    pub fn update(
        &mut self,
        upgrades_message: PendingUpgradesMessage,
        clock: Clock,
    ) -> Task<PendingUpgradesMessage> {
        let PendingUpgradesMessage::Firmware(upgrades) = upgrades_message;
        self.firmware.receive(upgrades, clock);
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: PendingUpgradesInteraction,
    ) -> Task<PendingUpgradesMessage> {
        match interaction {
            PendingUpgradesInteraction::OpenTerminal(terminal) => terminal.open(),
        }
    }
}

pub struct AvailableUpgrades<'model> {
    pub pending_upgrades: &'model PendingUpgradesGroup,
}

impl AvailableUpgrades<'_> {
    fn listed_firmware(&self) -> Option<&Vec<FirmwareUpgrade>> {
        self.pending_upgrades
            .firmware
            .get()
            .filter(|upgrades| !upgrades.is_empty())
    }
}

impl<'model> PanelNode<'model> for AvailableUpgrades<'model> {
    type Message = PendingUpgradesMessage;
    type Interaction = PendingUpgradesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Available upgrades")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ArrowCircleUp(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.pending_upgrades
            .firmware
            .hover_card_with(vec![Section::new(
                "Count",
                dictionary_table(self.listed_firmware().map(|upgrades| {
                    LabeledValue::new(firmware_upgrades::LABEL, Quantity::count(upgrades.len()))
                })),
            )])
    }
}

impl<'model> Indicator<'model> for AvailableUpgrades<'model> {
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
            badge: match self.listed_firmware().map_or(0, Vec::len) {
                0 => ReadoutBadge::Unbadged,
                total => ReadoutBadge::Counted(total),
            },
            ..IndicatorReadout::default()
        }
    }
}

impl<'model> PanelNode<'model> for &'model PendingUpgradesGroup {
    type Message = PendingUpgradesMessage;
    type Interaction = PendingUpgradesInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::PendingUpgrades.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ArrowFatLinesUp(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let pending_upgrades = *self;
        vec![
            ErasedIndicator(AvailableUpgrades { pending_upgrades }).into(),
            ErasedIndicator(FirmwareUpgrades {
                pending_upgrades,
                install: PendingUpgradesInteraction::OpenTerminal(TerminalCommand::running(
                    config,
                    ["fwupdmgr", "update"].map(String::from),
                )),
            })
            .into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for &'model PendingUpgradesGroup {
    type Headline = ErasedIndicator<AvailableUpgrades<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::PendingUpgrades)
    }

    fn headline(&self) -> ErasedIndicator<AvailableUpgrades<'model>> {
        ErasedIndicator(AvailableUpgrades {
            pending_upgrades: self,
        })
    }
}
