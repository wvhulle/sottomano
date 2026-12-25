use corredo::engagement::Engagement;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::ToastBell,
    node_tree::{BusLink, CardedNode, NodeValue},
};
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription,
    hover_cards::hover_card_body::shown_hover_card::{AlertWatch, HoverCard},
};
use sottomano_system_readings::{
    Source, host_machine_identity::fwupd_firmware_upgrades::FirmwareUpgradesSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod available_upgrades;
mod firmware_upgrades;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::badged,
    node_tree::{
        DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::host_machine_identity::fwupd_firmware_upgrades::FirmwareUpgrade;
use sottomano_toml_config::Config;

use self::{
    available_upgrades::AvailableUpgrades,
    firmware_upgrades::{FirmwareUpgrades, FirmwareUpgradesMessage, firmware_upgrades_alert},
};
use crate::services_menu::row_shown;

pub struct PendingUpgradesGroup {
    pub firmware: LatestSourceValue<FirmwareUpgradesSource>,
    pub available_upgrades: AvailableUpgrades,
    pub firmware_upgrades: FirmwareUpgrades,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum PendingUpgradesMessage {
    Firmware(Result<Vec<FirmwareUpgrade>, <FirmwareUpgradesSource as Source>::SourceError>),
    AvailableUpgrades(NodeStateMessage),
    FirmwareUpgrades(FirmwareUpgradesMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PendingUpgradesMessage {
    fn from(message: NodeStateMessage) -> Self {
        PendingUpgradesMessage::State(message)
    }
}

impl Default for PendingUpgradesGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::PendingUpgrades,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            system_bus: BusLink::Connecting,
            firmware: LatestSourceValue::default(),
            available_upgrades: AvailableUpgrades {
                state: row_state(available_upgrades::AVAILABLE_UPGRADES_NAME),
            },
            firmware_upgrades: FirmwareUpgrades {
                state: IndicatorState {
                    bell: ToastBell::Present {
                        default_watch: AlertWatch::Unwatched,
                    },
                    ..row_state(firmware_upgrades::LABEL)
                },
            },
            state,
        }
    }
}

impl PendingUpgradesGroup {
    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, PendingUpgradesMessage> {
        self.available_upgrades
            .view(config, clock, place, &self.firmware, &self.state)
            .map(PendingUpgradesMessage::AvailableUpgrades)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PendingUpgradesMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, PendingUpgradesMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            row_shown(
                place,
                Presence::Listed,
                self.available_upgrades.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.available_upgrades.state,
                    self.headline_view(config, clock, place),
                )
            }),
            row_shown(
                place,
                self.presence_of_firmware_upgrades(),
                self.firmware_upgrades.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.firmware_upgrades.state,
                    self.firmware_upgrades
                        .view(config, clock, place, &self.firmware, &self.state)
                        .map(PendingUpgradesMessage::FirmwareUpgrades),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PendingUpgradesMessage> {
        NodeAction::Batch(vec![
            self.available_upgrades
                .update(message.clone(), config, clock, &self.state)
                .map(PendingUpgradesMessage::AvailableUpgrades),
            self.firmware_upgrades
                .update(
                    FirmwareUpgradesMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(PendingUpgradesMessage::FirmwareUpgrades),
        ])
    }

    #[must_use]
    pub fn presence_of_firmware_upgrades(&self) -> Presence {
        let firmware = &self.firmware;
        match NodeValue::from(firmware) {
            NodeValue::Fresh(upgrades) | NodeValue::Stale(upgrades) if upgrades.is_empty() => {
                Presence::Unlisted
            }
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
            NodeValue::Missing(cause) => cause.presence(),
        }
    }
}

impl PanelNode for PendingUpgradesGroup {
    type Message = PendingUpgradesMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PendingUpgradesMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, PendingUpgradesMessage> {
            IconGlyph::from(Phosphor::ArrowFatLinesUp(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(
                        self.state
                            .toggles(config, [self.firmware_upgrades.state.bell]),
                    ),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => badged(
                config,
                row![
                    icon_view(config),
                    self.headline_view(config, clock, placement)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
                AvailableUpgrades::badge(&self.firmware),
                StatusLook::default(),
            ),
        }
    }

    fn update(
        &mut self,
        message: PendingUpgradesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<PendingUpgradesMessage> {
        match message {
            PendingUpgradesMessage::Firmware(delivery) => {
                self.firmware.receive(delivery, clock);
                let Some(upgrades) = self.firmware.get() else {
                    return NodeAction::None;
                };
                self.firmware_upgrades
                    .state
                    .raised(
                        &firmware_upgrades_alert(upgrades, config),
                        &self.firmware_upgrades.name(),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(PendingUpgradesMessage::FirmwareUpgrades)
            }
            PendingUpgradesMessage::AvailableUpgrades(message) => self
                .available_upgrades
                .update(message, config, clock, &self.state)
                .map(PendingUpgradesMessage::AvailableUpgrades),
            PendingUpgradesMessage::FirmwareUpgrades(message) => self
                .firmware_upgrades
                .update(message, config, clock, &self.state)
                .map(PendingUpgradesMessage::FirmwareUpgrades),
            PendingUpgradesMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            PendingUpgradesMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<PendingUpgradesMessage> {
        let readers_live = [
            self.state.liveness(),
            self.available_upgrades.state.liveness(&self.state),
            self.firmware_upgrades.state.liveness(&self.state),
        ]
        .iter()
        .any(|liveness| *liveness != Liveness::Closed);
        if readers_live {
            self.system_bus
                .subscription(|system_bus| {
                    source_subscription(FirmwareUpgradesSource { system_bus })
                })
                .map(PendingUpgradesMessage::Firmware)
        } else {
            Subscription::none()
        }
    }
}

impl PendingUpgradesGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::PendingUpgrades.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.available_upgrades.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.available_upgrades.name() => Some(
                self.available_upgrades
                    .hover_card(config, clock, &self.firmware, &self.state),
            ),
            name if *name == self.firmware_upgrades.name() => Some(
                self.firmware_upgrades
                    .hover_card(config, clock, &self.firmware, &self.state),
            ),
            _ => None,
        }
    }
}
