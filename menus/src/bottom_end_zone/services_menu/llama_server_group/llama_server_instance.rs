use std::borrow::Cow;

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey,
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    ai_usage_spend::llama_server_slots::{DecodeRate, LlamaServer, LlamaServerUnit},
    system_protocol_clients::dbus_desktop_buses::{OnBus, ScopeBus},
    systemd_units_journal::{SystemdUnitScope, unit_active_state::UnitActivity},
};
use sottomano_toml_config::Config;

use super::{
    LlamaServerInput, SERVER_SWITCH,
    context_fill::{ContextFillRow, fullest_busy_slot},
    generation_rate::GenerationRateRow,
    loaded_model::{ServedModelRow, llama_model_status_cell},
    server_switch::{ServerSwitchInput, ServerSwitchMessage, ServerSwitchRow},
    slot_occupancy::SlotOccupancyRow,
};
use crate::{
    bottom_end_zone::services_menu::row_shown,
    group_indicators::{
        node_tree::{
            BusLink, GroupSetting, IndicatorState, Liveness, NodeAction, NodeCard, NodeFeed,
            NodePlace, NodeStateMessage, PanelNode, Presence, RestoredStates,
        },
        subscribed_snapshot::SubscribedSnapshot,
        unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchFace},
    },
};

pub struct LlamaServerInstance {
    pub discovered: LlamaServerUnit,
    pub server: SubscribedSnapshot<LlamaServer>,
    pub served_model: ServedModelRow,
    pub generation_rate: GenerationRateRow,
    pub slot_occupancy: SlotOccupancyRow,
    pub context_fill: ContextFillRow,
    pub server_switch: ServerSwitchRow,
    pub scope_bus: BusLink<ScopeBus>,
}

#[derive(Debug, Clone)]
pub enum LlamaInstanceMessage {
    Server(SnapshotDelivery<LlamaServer>),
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
        inherited: GroupSetting,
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
            restored.prepare(&mut state, &inherited);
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
            server: SubscribedSnapshot::default(),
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

    pub fn row_liveness(&self) -> [Liveness; 5] {
        [
            self.served_model.state.liveness(),
            self.generation_rate.state.liveness(),
            self.slot_occupancy.state.liveness(),
            self.context_fill.state.liveness(),
            self.server_switch.state.liveness(),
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
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LlamaInstanceMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            IndicatorState::menu_item,
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        placed: impl Fn(&IndicatorState, Element<'node, LlamaInstanceMessage>) -> Placed,
    ) -> Vec<Placed> {
        let shown = |pin| row_shown(place, Presence::Listed, pin);
        let server_rows = self.running_server().into_iter().flat_map(|server| {
            let input = LlamaServerInput { server, place };
            let server_busy = server.busy_slots().next().is_some();
            let measured_rate = matches!(server.generation_rate, DecodeRate::Measured(_));
            let generation_rate =
                (server_busy && measured_rate && shown(self.generation_rate.state.effective_pin()))
                    .then(|| {
                        placed(
                            &self.generation_rate.state,
                            self.generation_rate
                                .view(config, clock, input)
                                .map(LlamaInstanceMessage::GenerationRate),
                        )
                    });
            let slot_occupancy = (!server.slots.is_empty()
                && shown(self.slot_occupancy.state.effective_pin()))
            .then(|| {
                placed(
                    &self.slot_occupancy.state,
                    self.slot_occupancy
                        .view(config, clock, input)
                        .map(LlamaInstanceMessage::SlotOccupancy),
                )
            });
            let context_fill = (server_busy
                && fullest_busy_slot(&server.slots).is_some()
                && shown(self.context_fill.state.effective_pin()))
            .then(|| {
                placed(
                    &self.context_fill.state,
                    self.context_fill
                        .view(config, clock, input)
                        .map(LlamaInstanceMessage::ContextFill),
                )
            });
            [shown(self.served_model.state.effective_pin()).then(|| {
                placed(
                    &self.served_model.state,
                    self.served_model
                        .view(config, clock, input)
                        .map(LlamaInstanceMessage::ServedModel),
                )
            })]
            .into_iter()
            .chain([generation_rate, slot_occupancy, context_fill])
            .flatten()
        });
        let switch_row = row_shown(
            place,
            self.server_switch.presence(),
            self.server_switch.state.effective_pin(),
        )
        .then(|| {
            placed(
                &self.server_switch.state,
                self.server_switch
                    .view(
                        config,
                        clock,
                        ServerSwitchInput {
                            readiness: self.readiness(),
                            place,
                        },
                    )
                    .map(LlamaInstanceMessage::ServerSwitch),
            )
        });
        server_rows.chain(switch_row).collect()
    }

    fn model_hover_card(&self, model_sections: Vec<Section>) -> Vec<Section> {
        let Some(server) = self.server.get() else {
            return Vec::new();
        };
        let resident = server.resident_model();
        let endpoint = &self.discovered.endpoint;
        let status_and_web_ui = Section::new(
            "Status",
            dictionary_table(
                resident
                    .map(|model| LabeledValue::new("Status", llama_model_status_cell(model.status)))
                    .into_iter()
                    .chain([LabeledValue::new(
                        "Web UI",
                        ValueCell::Link {
                            label: endpoint.clone(),
                            url: endpoint.clone(),
                        },
                    )]),
            ),
        );
        let available_models = Section::new(
            "Available models",
            dictionary_table(
                server
                    .models
                    .iter()
                    .filter(|model| Some(*model) != resident)
                    .map(|model| {
                        LabeledValue::new(model.id.clone(), llama_model_status_cell(model.status))
                    }),
            ),
        );
        self.server
            .hover_card_with(vec![status_and_web_ui, available_models])
            .into_iter()
            .chain(model_sections)
            .collect()
    }

    pub fn card(&self, row: &NodeName, config: &Config, model_sections: Vec<Section>) -> NodeCard {
        let place = NodePlace::PanelItem;
        let server_input = |server| LlamaServerInput { server, place };
        let card = match row {
            name if *name == self.served_model.name() => self.server.get().map(|server| {
                NodeCard::described(
                    self.model_hover_card(model_sections),
                    &self.served_model.gestures(config, server_input(server)),
                )
            }),
            name if *name == self.generation_rate.name() => self.server.get().map(|server| {
                NodeCard::described(
                    self.generation_rate.sections(server),
                    &self.generation_rate.gestures(config, server_input(server)),
                )
            }),
            name if *name == self.slot_occupancy.name() => self.server.get().map(|server| {
                NodeCard::described(
                    self.slot_occupancy.sections(server),
                    &self.slot_occupancy.gestures(config, server_input(server)),
                )
            }),
            name if *name == self.context_fill.name() => self.server.get().map(|server| {
                NodeCard::described(
                    self.context_fill.sections(server),
                    &self.context_fill.gestures(config, server_input(server)),
                )
            }),
            name if *name == self.server_switch.name() => {
                let readiness = self.readiness();
                Some(NodeCard::described(
                    self.server_switch.switch.hover_card(readiness),
                    &self
                        .server_switch
                        .gestures(config, ServerSwitchInput { readiness, place }),
                ))
            }
            _ => None,
        };
        card.unwrap_or_default()
    }

    pub fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LlamaInstanceMessage> {
        self.scope_bus
            .adopt_for_scope(self.discovered.unit.scope, message);
        NodeAction::Batch(vec![
            self.served_model
                .update(message.clone(), config, clock)
                .map(LlamaInstanceMessage::ServedModel),
            self.generation_rate
                .update(message.clone(), config, clock)
                .map(LlamaInstanceMessage::GenerationRate),
            self.slot_occupancy
                .update(message.clone(), config, clock)
                .map(LlamaInstanceMessage::SlotOccupancy),
            self.context_fill
                .update(message.clone(), config, clock)
                .map(LlamaInstanceMessage::ContextFill),
            self.server_switch
                .update(ServerSwitchMessage::State(message.clone()), config, clock)
                .map(LlamaInstanceMessage::ServerSwitch),
        ])
    }

    pub fn update(
        &mut self,
        message: LlamaInstanceMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LlamaInstanceMessage> {
        match message {
            LlamaInstanceMessage::Server(delivery) => {
                self.server.receive(delivery, clock);
                NodeAction::None
            }
            LlamaInstanceMessage::ServedModel(message) => self
                .served_model
                .update(message, config, clock)
                .map(LlamaInstanceMessage::ServedModel),
            LlamaInstanceMessage::GenerationRate(message) => self
                .generation_rate
                .update(message, config, clock)
                .map(LlamaInstanceMessage::GenerationRate),
            LlamaInstanceMessage::SlotOccupancy(message) => self
                .slot_occupancy
                .update(message, config, clock)
                .map(LlamaInstanceMessage::SlotOccupancy),
            LlamaInstanceMessage::ContextFill(message) => self
                .context_fill
                .update(message, config, clock)
                .map(LlamaInstanceMessage::ContextFill),
            LlamaInstanceMessage::ServerSwitch(message) => self
                .server_switch
                .update(message, config, clock)
                .map(LlamaInstanceMessage::ServerSwitch),
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<LlamaInstanceMessage> {
        Subscription::batch([
            self.server_switch
                .subscription(config)
                .map(LlamaInstanceMessage::ServerSwitch),
            NodeFeed::keyed_on_bus::<LlamaServer, _, LlamaServerUnit>(
                &self.scope_bus,
                self.discovered.clone(),
                |bus, inputs| OnBus { bus, inputs },
                |_discovered, delivery| LlamaInstanceMessage::Server(delivery),
            )
            .subscription(),
        ])
    }
}
