use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
        NodeStateMessage, panel_node::PanelNode, toasting_indicator,
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::source_subscription, clock::Clock, terminal_command::TerminalCommand,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::pending_upgrade_indicators::PendingUpgradeKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::fwupd_firmware_upgrades::{FirmwareUpgrade, FirmwareUpgradesSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{available_upgrades::AvailableUpgrades, firmware_upgrades::FirmwareUpgrades};
use crate::services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage};

mod available_upgrades;
mod firmware_upgrades;

#[derive(Debug, Clone)]
pub enum FirmwareInstallMessage {
    Install(TerminalCommand),
}

#[derive(Debug, Clone)]
pub enum PendingUpgradesMessage {
    Firmware(Result<Vec<FirmwareUpgrade>, <FirmwareUpgradesSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<PendingUpgradeKey, FirmwareInstallMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct PendingUpgradesInput<'parent> {
    pub firmware: &'parent LatestSourceValue<FirmwareUpgradesSource>,
    pub group_state: &'parent GroupState,
}

impl PendingUpgradesInput<'_> {
    fn badge(&self) -> ReadoutBadge {
        match self.firmware.get().map_or(0, Vec::len) {
            0 => ReadoutBadge::Unbadged,
            upgrade_count => ReadoutBadge::Counted(upgrade_count),
        }
    }
}

pub struct PendingUpgradesGroup {
    pub firmware: LatestSourceValue<FirmwareUpgradesSource>,
    pub system_bus: BusLink<SystemBus>,
    pub indicators: BTreeMap<PendingUpgradeKey, Box<dyn IndicatorNode<PendingUpgradesGroup>>>,
    pub state: GroupState,
}

impl Default for PendingUpgradesGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::PendingUpgrades,
        ));
        Self {
            firmware: LatestSourceValue::default(),
            system_bus: BusLink::Connecting,
            indicators: {
                let indicators: [(
                    PendingUpgradeKey,
                    Box<dyn IndicatorNode<PendingUpgradesGroup>>,
                ); 2] = [
                    (
                        PendingUpgradeKey::AvailableUpgrades,
                        Box::new(AvailableUpgrades::default()),
                    ),
                    (
                        PendingUpgradeKey::FirmwareUpgrades,
                        toasting_indicator(AlertWatch::Unwatched, FirmwareUpgrades::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl From<KeyedChildEvent<PendingUpgradeKey, FirmwareInstallMessage>> for PendingUpgradesMessage {
    fn from(event: KeyedChildEvent<PendingUpgradeKey, FirmwareInstallMessage>) -> Self {
        PendingUpgradesMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PendingUpgradesMessage {
    fn from(message: NodeStateMessage) -> Self {
        PendingUpgradesMessage::State(message)
    }
}

impl Index<PendingUpgradeKey> for PendingUpgradesGroup {
    type Output = dyn IndicatorNode<PendingUpgradesGroup>;

    fn index(&self, key: PendingUpgradeKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for PendingUpgradesGroup {
    type ChildKey = PendingUpgradeKey;
    type Child = dyn IndicatorNode<PendingUpgradesGroup>;
    type ChildMessage = FirmwareInstallMessage;
    type ChildInput<'parent> = PendingUpgradesInput<'parent>;
    type Message = PendingUpgradesMessage;

    fn child_keys(&self) -> impl Iterator<Item = PendingUpgradeKey> {
        self.indicators.keys().copied()
    }
}

impl Display for PendingUpgradesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::PendingUpgrades.title())
    }
}

impl GroupNode for PendingUpgradesGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> PendingUpgradesInput<'_> {
        PendingUpgradesInput {
            firmware: &self.firmware,
            group_state: &self.state,
        }
    }

    fn headline<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: match placement {
                DrawPlacement::PanelItem | DrawPlacement::Handle(_) => badged(
                    config,
                    IconGlyph::from(Phosphor::ArrowFatLinesUp(Weight::Regular))
                        .view(config.theme.font.icon_size_px, text_color),
                    self.child_input(input).badge(),
                    StatusLook::default(),
                ),
                DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => {
                    IconGlyph::from(Phosphor::ArrowFatLinesUp(Weight::Regular))
                        .view(config.theme.font.icon_size_px, text_color)
                }
            },
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[PendingUpgradeKey::AvailableUpgrades].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        message: PendingUpgradesMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PendingUpgradesMessage> {
        match message {
            PendingUpgradesMessage::Firmware(delivery) => {
                self.firmware.receive(delivery, clock);
                let input = PendingUpgradesInput {
                    firmware: &self.firmware,
                    group_state: &self.state,
                };
                Self::readings_changed(
                    &mut self.indicators,
                    |changed_key| *changed_key == PendingUpgradeKey::FirmwareUpgrades,
                    input,
                    &self.state,
                    config,
                    clock,
                )
            }
            PendingUpgradesMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = PendingUpgradesInput {
                    firmware: &self.firmware,
                    group_state: &self.state,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    &self.state,
                    config,
                    clock,
                )
            }
            PendingUpgradesMessage::State(message) => {
                self.system_bus.adopt(&message);
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<PendingUpgradesMessage> {
        let indicator_liveness = self.liveness_among(self.child_keys(), &self.state);
        match self.state.liveness() {
            Liveness::Closed if indicator_liveness == Liveness::Closed => Subscription::none(),
            Liveness::Closed | Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(FirmwareUpgradesSource { system_bus })
                })
                .map(PendingUpgradesMessage::Firmware),
        }
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, PendingUpgradesMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, PendingUpgradesMessage>) -> Self {
        ServicesMenuMessage::PendingUpgrades(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for PendingUpgradesMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::PendingUpgrades(message) => Ok(message),
            other => Err(other),
        }
    }
}
