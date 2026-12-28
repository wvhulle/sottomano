use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::pending_upgrade_indicators::PendingUpgradeKey,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::fwupd_firmware_upgrades::{FirmwareUpgrade, FirmwareUpgradesSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{available_upgrades::AvailableUpgrades, firmware_upgrades::FirmwareUpgrades};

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
    pub indicators: ChildNodes<PendingUpgradesGroup>,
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
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    PendingUpgradeKey::AvailableUpgrades,
                    AvailableUpgrades::default(),
                )
                .toasting(
                    &state,
                    PendingUpgradeKey::FirmwareUpgrades,
                    AlertWatch::Unwatched,
                    FirmwareUpgrades::default(),
                ),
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
        &self.indicators[key]
    }
}

impl PanelNode for PendingUpgradesGroup {
    type ChildKey = PendingUpgradeKey;
    type Child = dyn IndicatorNode<PendingUpgradesGroup>;
    type ChildMessage = FirmwareInstallMessage;
    type ChildInput<'parent> = PendingUpgradesInput<'parent>;
    type Message = PendingUpgradesMessage;

    fn child_keys(&self) -> impl Iterator<Item = PendingUpgradeKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for PendingUpgradesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::PendingUpgrades.title())
    }
}

impl PendingUpgradesGroup {
    const fn input(&self) -> PendingUpgradesInput<'_> {
        PendingUpgradesInput {
            firmware: &self.firmware,
            group_state: &self.state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PendingUpgradesMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, PendingUpgradesMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: match placement {
                    DrawPlacement::PanelItem | DrawPlacement::Handle(_) => badged(
                        config,
                        IconGlyph::from(Phosphor::ArrowFatLinesUp(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color),
                        self.input().badge(),
                        StatusLook::default(),
                    ),
                    DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => {
                        IconGlyph::from(Phosphor::ArrowFatLinesUp(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color)
                    }
                },
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::fixed(PendingUpgradeKey::AvailableUpgrades.title());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: PendingUpgradesMessage,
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
                self.indicators.reading_changed(
                    PendingUpgradeKey::FirmwareUpgrades,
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
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            PendingUpgradesMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<PendingUpgradesMessage> {
        let indicator_liveness = self
            .indicators
            .liveness_among(self.child_keys(), &self.state);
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
