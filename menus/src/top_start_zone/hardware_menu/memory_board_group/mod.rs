use std::collections::BTreeMap;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    cpu_memory_compute::{
        memory_growth_trend::MemoryGrowth, memory_module_temperatures::MemoryModuleTemperatures,
        memory_stall_pressure::MemoryStallPressure, memory_usage::Memory,
        swap_paging_activity::SwapActivity,
    },
    host_machine_identity::udev_hardware_identity::HostHardware,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    memory_growth::{MemoryGrowthMessage, MemoryGrowthTrend},
    memory_row_lists::keyed_rows_update,
    memory_slot::MemorySlot,
    memory_usage::{MemoryUsage, MemoryUsageMessage},
    module_temperature::ModuleTemperature,
    stall_pressure::{StallPressure, StallPressureMessage},
    swap_activity::{SwapPaging, SwapPagingMessage},
};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, BusLink, GroupState, IndicatorState, Liveness, NodeAction, NodeCard,
        NodeFeed, NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
        RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub mod memory_growth;
mod memory_row_lists;
mod memory_slot;
pub mod memory_usage;
mod module_temperature;
pub mod stall_pressure;
pub mod swap_activity;

#[derive(Default)]
pub struct MemoryBoardReadings {
    pub hardware: SubscribedSnapshot<HostHardware>,
    pub module_temperatures: SubscribedSnapshot<MemoryModuleTemperatures>,
}

#[derive(Clone, Copy)]
pub struct MemoryRowInput<'input> {
    pub readings: &'input MemoryBoardReadings,
    pub place: NodePlace,
}

pub struct MemoryBoardGroup {
    pub readings: MemoryBoardReadings,
    pub memory_usage: MemoryUsage,
    pub memory_growth: MemoryGrowthTrend,
    pub stall_pressure: StallPressure,
    pub swap_paging: SwapPaging,
    pub memory_slots: BTreeMap<String, MemorySlot>,
    pub module_temperatures: BTreeMap<String, ModuleTemperature>,
    pub stored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MemoryBoardMessage {
    Hardware(Box<SnapshotDelivery<HostHardware>>),
    ModuleTemperatures(SnapshotDelivery<MemoryModuleTemperatures>),
    MemoryUsage(MemoryUsageMessage),
    MemoryGrowth(MemoryGrowthMessage),
    StallPressure(StallPressureMessage),
    SwapPaging(SwapPagingMessage),
    MemorySlot(String, NodeStateMessage),
    ModuleTemperature(String, NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MemoryBoardMessage {
    fn from(message: NodeStateMessage) -> Self {
        MemoryBoardMessage::State(message)
    }
}

fn any_live(livenesses: impl IntoIterator<Item = Liveness>) -> bool {
    livenesses
        .into_iter()
        .any(|liveness| liveness != Liveness::Closed)
}

impl MemoryBoardGroup {
    #[must_use]
    pub fn new() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::MemoryBoard,
            ))
        };
        let alerting_state = |name| IndicatorState {
            alerting: AlertDeclaration::Declared,
            ..IndicatorState::from(state.row_key(NodeName::fixed(name)))
        };
        Self {
            system_bus: BusLink::Disconnected,
            readings: MemoryBoardReadings::default(),
            memory_usage: MemoryUsage {
                memory: SubscribedSnapshot::default(),
                memory_processes: SubscribedSnapshot::default(),
                state: IndicatorState {
                    default_watch: AlertWatch::Watched,
                    ..alerting_state(Memory::NAME)
                },
            },
            memory_growth: MemoryGrowthTrend {
                growth: SubscribedSnapshot::default(),
                state: alerting_state(MemoryGrowth::NAME),
            },
            stall_pressure: StallPressure {
                pressure: SubscribedSnapshot::default(),
                state: alerting_state(MemoryStallPressure::NAME),
            },
            swap_paging: SwapPaging {
                activity: SubscribedSnapshot::default(),
                swapped_processes: SubscribedSnapshot::default(),
                state: alerting_state(SwapActivity::NAME),
            },
            memory_slots: BTreeMap::new(),
            module_temperatures: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
            state,
        }
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::MemoryBoard.title())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, MemoryBoardMessage> {
        IconGlyph::from(Phosphor::Database(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn row_input(&self, place: NodePlace) -> MemoryRowInput<'_> {
        MemoryRowInput {
            readings: &self.readings,
            place,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MemoryBoardMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_row_state| true,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, MemoryBoardMessage>) -> Placed,
    ) -> Vec<Placed> {
        let fixed_rows = [
            shown(&self.memory_usage.state).then(|| {
                placed(
                    &self.memory_usage.state,
                    self.memory_usage
                        .view(config, clock, place)
                        .map(MemoryBoardMessage::MemoryUsage),
                )
            }),
            shown(&self.memory_growth.state).then(|| {
                placed(
                    &self.memory_growth.state,
                    self.memory_growth
                        .view(config, clock, place)
                        .map(MemoryBoardMessage::MemoryGrowth),
                )
            }),
            shown(&self.stall_pressure.state).then(|| {
                placed(
                    &self.stall_pressure.state,
                    self.stall_pressure
                        .view(config, clock, place)
                        .map(MemoryBoardMessage::StallPressure),
                )
            }),
            (self.swap_paging.presence() == Presence::Listed && shown(&self.swap_paging.state))
                .then(|| {
                    placed(
                        &self.swap_paging.state,
                        self.swap_paging
                            .view(config, clock, place)
                            .map(MemoryBoardMessage::SwapPaging),
                    )
                }),
        ]
        .into_iter()
        .flatten();
        let slot_rows = self
            .memory_slots
            .iter()
            .filter(|(_, row_node)| shown(&row_node.state))
            .map(|(key, slot)| {
                let slot_key = key.clone();
                placed(
                    &slot.state,
                    slot.view(config, clock, self.row_input(place))
                        .map(move |message| {
                            MemoryBoardMessage::MemorySlot(slot_key.clone(), message)
                        }),
                )
            });
        let module_rows = self
            .module_temperatures
            .iter()
            .filter(|(_, row_node)| shown(&row_node.state))
            .map(|(key, module)| {
                let module_key = key.clone();
                placed(
                    &module.state,
                    module
                        .view(config, clock, self.row_input(place))
                        .map(move |message| {
                            MemoryBoardMessage::ModuleTemperature(module_key.clone(), message)
                        }),
                )
            });
        fixed_rows.chain(slot_rows).chain(module_rows).collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config) -> NodeCard {
        let headline_name = self.memory_usage.name();
        let row = self.state.headline_row(row, &headline_name);
        let readings = &self.readings;
        match row {
            name if *name == self.memory_usage.name() => NodeCard::described(
                self.memory_usage.sections(),
                &self.memory_usage.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.memory_growth.name() => NodeCard::described(
                self.memory_growth.sections(),
                &self.memory_growth.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.stall_pressure.name() => NodeCard::described(
                self.stall_pressure.sections(),
                &self.stall_pressure.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.swap_paging.name() => NodeCard::described(
                self.swap_paging.sections(),
                &self.swap_paging.gestures(config, NodePlace::PanelItem),
            ),
            name => self
                .memory_slots
                .values()
                .find(|slot| slot.name == *name)
                .map(|slot| {
                    NodeCard::described(
                        slot.sections(readings),
                        &slot.gestures(config, self.row_input(NodePlace::PanelItem)),
                    )
                })
                .or_else(|| {
                    self.module_temperatures
                        .values()
                        .find(|module| module.name() == *name)
                        .map(|module| {
                            NodeCard::described(
                                module.sections(readings),
                                &module.gestures(config, self.row_input(NodePlace::PanelItem)),
                            )
                        })
                })
                .unwrap_or_else(NodeCard::default),
        }
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        let slot_keys: Vec<String> = self.memory_slots.keys().cloned().collect();
        let module_keys: Vec<String> = self.module_temperatures.keys().cloned().collect();
        NodeAction::Batch(vec![
            self.memory_usage
                .update(MemoryUsageMessage::State(message.clone()), config, clock)
                .map(MemoryBoardMessage::MemoryUsage),
            self.memory_growth
                .update(MemoryGrowthMessage::State(message.clone()), config, clock)
                .map(MemoryBoardMessage::MemoryGrowth),
            self.stall_pressure
                .update(StallPressureMessage::State(message.clone()), config, clock)
                .map(MemoryBoardMessage::StallPressure),
            self.swap_paging
                .update(SwapPagingMessage::State(message.clone()), config, clock)
                .map(MemoryBoardMessage::SwapPaging),
            keyed_rows_update(
                &mut self.memory_slots,
                &slot_keys,
                message,
                MemoryBoardMessage::MemorySlot,
                config,
                clock,
            ),
            keyed_rows_update(
                &mut self.module_temperatures,
                &module_keys,
                message,
                MemoryBoardMessage::ModuleTemperature,
                config,
                clock,
            ),
        ])
    }
}

impl PanelNode for MemoryBoardGroup {
    type Message = MemoryBoardMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, MemoryBoardMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.memory_usage.value_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |row_state| row_state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => {
                row![self.icon_view(config), self.memory_usage.value_view(config)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: MemoryBoardMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MemoryBoardMessage> {
        match message {
            MemoryBoardMessage::Hardware(delivery) => {
                self.readings.hardware.receive(*delivery, clock);
                self.reconcile_slots();
                NodeAction::None
            }
            MemoryBoardMessage::ModuleTemperatures(delivery) => {
                self.readings.module_temperatures.receive(delivery, clock);
                self.reconcile_modules();
                NodeAction::None
            }
            MemoryBoardMessage::MemoryUsage(message) => self
                .memory_usage
                .update(message, config, clock)
                .map(MemoryBoardMessage::MemoryUsage),
            MemoryBoardMessage::MemoryGrowth(message) => self
                .memory_growth
                .update(message, config, clock)
                .map(MemoryBoardMessage::MemoryGrowth),
            MemoryBoardMessage::StallPressure(message) => self
                .stall_pressure
                .update(message, config, clock)
                .map(MemoryBoardMessage::StallPressure),
            MemoryBoardMessage::SwapPaging(message) => self
                .swap_paging
                .update(message, config, clock)
                .map(MemoryBoardMessage::SwapPaging),
            MemoryBoardMessage::MemorySlot(key, message) => keyed_rows_update(
                &mut self.memory_slots,
                &[key],
                &message,
                MemoryBoardMessage::MemorySlot,
                config,
                clock,
            ),
            MemoryBoardMessage::ModuleTemperature(key, message) => keyed_rows_update(
                &mut self.module_temperatures,
                &[key],
                &message,
                MemoryBoardMessage::ModuleTemperature,
                config,
                clock,
            ),
            MemoryBoardMessage::State(NodeStateMessage::Restore(stored)) => {
                self.stored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            MemoryBoardMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<MemoryBoardMessage> {
        let group_liveness = self.state.liveness();
        let hardware = if any_live(
            std::iter::once(group_liveness)
                .chain(self.memory_slots.values().map(|slot| slot.state.liveness())),
        ) {
            NodeFeed::on_bus::<HostHardware, _>(
                &self.system_bus,
                |bus, ()| bus,
                |delivery| MemoryBoardMessage::Hardware(Box::new(delivery)),
            )
            .subscription()
        } else {
            Subscription::none()
        };
        let module_temperatures = if any_live(
            std::iter::once(group_liveness).chain(
                self.module_temperatures
                    .values()
                    .map(|module| module.state.liveness()),
            ),
        ) {
            NodeFeed::snapshot_feed::<MemoryModuleTemperatures>(
                (),
                MemoryBoardMessage::ModuleTemperatures,
            )
            .subscription()
        } else {
            Subscription::none()
        };
        Subscription::batch([
            hardware,
            module_temperatures,
            self.memory_usage
                .subscription(config)
                .map(MemoryBoardMessage::MemoryUsage),
            self.memory_growth
                .subscription(config)
                .map(MemoryBoardMessage::MemoryGrowth),
            self.stall_pressure
                .subscription(config)
                .map(MemoryBoardMessage::StallPressure),
            self.swap_paging
                .subscription(config)
                .map(MemoryBoardMessage::SwapPaging),
        ])
    }
}
