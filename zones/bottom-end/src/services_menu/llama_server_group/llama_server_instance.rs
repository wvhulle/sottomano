use std::{borrow::Cow, sync::Arc};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, PanelNode, Presence, RestoredStates,
    },
    unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchFace},
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::llama_server_slots::{DecodeRate, LlamaServer, LlamaServerUnit},
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::{SystemdUnitScope, unit_active_state::UnitActivity},
};
use sottomano_toml_config::Config;

use super::{
    SERVER_SWITCH,
    context_fill::{ContextFillRow, fullest_busy_slot},
    generation_rate::GenerationRateRow,
    loaded_model::{LoadedModelCards, ServedModelFromParent, ServedModelRow},
    server_switch::{ServerSwitchFromParent, ServerSwitchMessage, ServerSwitchRow},
    slot_occupancy::SlotOccupancyRow,
};
use crate::services_menu::row_shown;

pub struct LlamaServerInstance {
    pub discovered: LlamaServerUnit,
    pub server: LatestSourceValue<LlamaServer>,
    pub served_model: ServedModelRow,
    pub generation_rate: GenerationRateRow,
    pub slot_occupancy: SlotOccupancyRow,
    pub context_fill: ContextFillRow,
    pub server_switch: ServerSwitchRow,
    pub scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone)]
pub enum LlamaInstanceMessage {
    Server(Result<Arc<LlamaServer>, <LlamaServer as Source>::SourceError>),
    ServedModel(NodeStateMessage),
    GenerationRate(NodeStateMessage),
    SlotOccupancy(NodeStateMessage),
    ContextFill(NodeStateMessage),
    ServerSwitch(ServerSwitchMessage),
}

impl From<NodeStateMessage> for LlamaInstanceMessage {
    fn from(message: NodeStateMessage) -> Self {
        LlamaInstanceMessage::ServedModel(message)
    }
}

impl LlamaServerInstance {
    pub fn new(
        scope: SystemdUnitScope,
        discovered: LlamaServerUnit,
        identity: &IndicatorGroupIdentity,
        restored: &RestoredStates,
        scope_bus: BusLink<ScopeBus>,
    ) -> Self {
        let unit_stem = discovered.unit.unit_name.trim_end_matches(".service");
        let server_label = match scope {
            SystemdUnitScope::UserSession => unit_stem.to_owned(),
            SystemdUnitScope::SystemWide => format!("system {unit_stem}"),
        };
        let row_state = |title: &str| {
            let mut state = IndicatorState::from(IndicatorKey {
                group: identity.clone(),
                name: Cow::Owned(title.to_owned()),
            });
            restored.prepare(&mut state);
            state
        };
        let titled = |suffix: &str| format!("{server_label} {suffix}");
        Self {
            scope_bus: scope_bus.clone(),
            served_model: ServedModelRow {
                state: row_state(&titled("loaded model")),
                title: titled("loaded model"),
            },
            generation_rate: GenerationRateRow {
                state: row_state(&titled("generation rate")),
                title: titled("generation rate"),
            },
            slot_occupancy: SlotOccupancyRow {
                state: row_state(&titled("busy slots")),
                title: titled("busy slots"),
            },
            context_fill: ContextFillRow {
                state: row_state(&titled("context fill")),
                title: titled("context fill"),
            },
            server_switch: ServerSwitchRow {
                state: row_state(&server_label),
                switch: UnitSwitch::new(
                    discovered.unit.clone(),
                    UnitSwitchFace {
                        name: server_label.clone().into(),
                        ..SERVER_SWITCH
                    },
                    scope_bus,
                ),
            },
            discovered,
            server: LatestSourceValue::default(),
        }
    }

    fn readiness(&self) -> ServiceReadiness {
        match self.server.get() {
            Some(_) => ServiceReadiness::Serving,
            None => ServiceReadiness::NotYetServing,
        }
    }

    pub fn running_server(&self) -> Option<&LlamaServer> {
        match self.server_switch.switch.activity() {
            Some(UnitActivity::Running) => self.server.get(),
            Some(UnitActivity::Starting | UnitActivity::Stopping | UnitActivity::Stopped)
            | None => None,
        }
    }

    pub fn row_liveness(&self, group_state: &GroupState) -> [Liveness; 5] {
        [
            self.served_model.state.liveness(group_state),
            self.generation_rate.state.liveness(group_state),
            self.slot_occupancy.state.liveness(group_state),
            self.context_fill.state.liveness(group_state),
            self.server_switch.state.liveness(group_state),
        ]
    }

    pub fn row_names(&self) -> [NodeName; 5] {
        [
            self.served_model.name(),
            self.generation_rate.name(),
            self.slot_occupancy.name(),
            self.context_fill.name(),
            self.server_switch.name(),
        ]
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        model_cards: &'node LoadedModelCards,
        layout: MenuRowLayout,
        group_state: &'node GroupState,
    ) -> Vec<MenuItem<'node, LlamaInstanceMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            model_cards,
            |row_state: &IndicatorState, element| row_state.menu_item(element, group_state),
            group_state,
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        model_cards: &'node LoadedModelCards,
        placed: impl Fn(&IndicatorState, Element<'node, LlamaInstanceMessage>) -> Placed,
        group_state: &'node GroupState,
    ) -> Vec<Placed> {
        let shown = |pin| row_shown(place, Presence::Listed, pin);
        let server_rows = self.running_server().into_iter().flat_map(|server| {
            let input = &self.server;
            let server_busy = server.busy_slots().next().is_some();
            let measured_rate = matches!(server.generation_rate, DecodeRate::Measured(_));
            let generation_rate = (server_busy
                && measured_rate
                && shown(self.generation_rate.state.effective_pin(group_state)))
            .then(|| {
                placed(
                    &self.generation_rate.state,
                    self.generation_rate
                        .view(config, clock, place, input, group_state)
                        .map(LlamaInstanceMessage::GenerationRate),
                )
            });
            let slot_occupancy = (!server.slots.is_empty()
                && shown(self.slot_occupancy.state.effective_pin(group_state)))
            .then(|| {
                placed(
                    &self.slot_occupancy.state,
                    self.slot_occupancy
                        .view(config, clock, place, input, group_state)
                        .map(LlamaInstanceMessage::SlotOccupancy),
                )
            });
            let context_fill = (server_busy
                && fullest_busy_slot(&server.slots).is_some()
                && shown(self.context_fill.state.effective_pin(group_state)))
            .then(|| {
                placed(
                    &self.context_fill.state,
                    self.context_fill
                        .view(config, clock, place, input, group_state)
                        .map(LlamaInstanceMessage::ContextFill),
                )
            });
            [
                shown(self.served_model.state.effective_pin(group_state)).then(|| {
                    placed(
                        &self.served_model.state,
                        self.served_model
                            .view(
                                config,
                                clock,
                                place,
                                ServedModelFromParent {
                                    server,
                                    server_snapshot: &self.server,
                                    endpoint: &self.discovered.endpoint,
                                    model_cards,
                                },
                                group_state,
                            )
                            .map(LlamaInstanceMessage::ServedModel),
                    )
                }),
            ]
            .into_iter()
            .chain([generation_rate, slot_occupancy, context_fill])
            .flatten()
        });
        let switch_row = row_shown(
            place,
            self.server_switch.presence(),
            self.server_switch.state.effective_pin(group_state),
        )
        .then(|| {
            placed(
                &self.server_switch.state,
                self.server_switch
                    .view(
                        config,
                        clock,
                        place,
                        ServerSwitchFromParent {
                            readiness: self.readiness(),
                        },
                        group_state,
                    )
                    .map(LlamaInstanceMessage::ServerSwitch),
            )
        });
        server_rows.chain(switch_row).collect()
    }

    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        model_cards: &LoadedModelCards,
        clock: Clock,
        group_state: &GroupState,
    ) -> Option<HoverCard> {
        match row {
            name if *name == self.served_model.name() => self.server.get().map(|server| {
                self.served_model.hover_card(
                    config,
                    clock,
                    ServedModelFromParent {
                        server,
                        server_snapshot: &self.server,
                        endpoint: &self.discovered.endpoint,
                        model_cards,
                    },
                    group_state,
                )
            }),
            name if *name == self.generation_rate.name() => {
                Some(
                    self.generation_rate
                        .hover_card(config, clock, &self.server, group_state),
                )
            }
            name if *name == self.slot_occupancy.name() => {
                Some(
                    self.slot_occupancy
                        .hover_card(config, clock, &self.server, group_state),
                )
            }
            name if *name == self.context_fill.name() => {
                Some(
                    self.context_fill
                        .hover_card(config, clock, &self.server, group_state),
                )
            }
            name if *name == self.server_switch.name() => {
                let readiness = self.readiness();
                Some(self.server_switch.hover_card(
                    config,
                    clock,
                    ServerSwitchFromParent { readiness },
                    group_state,
                ))
            }
            _ => None,
        }
    }

    pub fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<LlamaInstanceMessage> {
        self.scope_bus
            .adopt_for_scope(self.discovered.unit.scope, message);
        NodeAction::Batch(vec![
            self.served_model
                .update(message.clone(), config, clock, group_state)
                .map(LlamaInstanceMessage::ServedModel),
            self.generation_rate
                .update(message.clone(), config, clock, group_state)
                .map(LlamaInstanceMessage::GenerationRate),
            self.slot_occupancy
                .update(message.clone(), config, clock, group_state)
                .map(LlamaInstanceMessage::SlotOccupancy),
            self.context_fill
                .update(message.clone(), config, clock, group_state)
                .map(LlamaInstanceMessage::ContextFill),
            self.server_switch
                .update(
                    ServerSwitchMessage::State(message.clone()),
                    config,
                    clock,
                    group_state,
                )
                .map(LlamaInstanceMessage::ServerSwitch),
        ])
    }

    pub fn update(
        &mut self,
        message: LlamaInstanceMessage,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<LlamaInstanceMessage> {
        match message {
            LlamaInstanceMessage::Server(delivery) => {
                self.server.receive_polled(delivery, clock);
                NodeAction::None
            }
            LlamaInstanceMessage::ServedModel(message) => self
                .served_model
                .update(message, config, clock, group_state)
                .map(LlamaInstanceMessage::ServedModel),
            LlamaInstanceMessage::GenerationRate(message) => self
                .generation_rate
                .update(message, config, clock, group_state)
                .map(LlamaInstanceMessage::GenerationRate),
            LlamaInstanceMessage::SlotOccupancy(message) => self
                .slot_occupancy
                .update(message, config, clock, group_state)
                .map(LlamaInstanceMessage::SlotOccupancy),
            LlamaInstanceMessage::ContextFill(message) => self
                .context_fill
                .update(message, config, clock, group_state)
                .map(LlamaInstanceMessage::ContextFill),
            LlamaInstanceMessage::ServerSwitch(message) => self
                .server_switch
                .update(message, config, clock, group_state)
                .map(LlamaInstanceMessage::ServerSwitch),
        }
    }

    pub fn subscription(
        &self,
        config: &Config,
        group_state: &GroupState,
    ) -> Subscription<LlamaInstanceMessage> {
        Subscription::batch([
            self.server_switch
                .subscription(config, group_state)
                .map(LlamaInstanceMessage::ServerSwitch),
            self.scope_bus
                .subscription(|bus| {
                    let subscription_key = self.discovered.clone();
                    let inputs = subscription_key.clone();
                    polled_subscription::<LlamaServer>(OnBus { bus, inputs }).with(subscription_key)
                })
                .map(|(_discovered, delivery)| LlamaInstanceMessage::Server(delivery)),
        ])
    }
}
