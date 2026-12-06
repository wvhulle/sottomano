use std::{collections::BTreeMap, mem::take};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
};
use sottomano_system_readings::{
    SnapshotDelivery,
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCard,
        llama_server_slots::{
            DecodeRate, LlamaModel, LlamaModelProps, LlamaServer, LlamaServerUnit,
        },
    },
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
    systemd_units_journal::{
        SystemdUnitScope, service_commands::ServiceCommands, unit_active_state::UnitActivity,
    },
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCard,
};
use uom::si::f64::Frequency;

use super::{
    LlamaServerInteraction, SERVER_SWITCH,
    context_fill_indicator::ContextFill,
    generation_rate_indicator::GenerationRate,
    loaded_model_indicator::{ServedModel, llama_model_status_cell},
    slot_occupancy_indicator::SlotOccupancy,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        subscribed_snapshot::SubscribedSnapshot,
        unit_switch::{ServiceReadiness, UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

struct ServerSamples {
    server_label: String,
    discovered: LlamaServerUnit,
    switch: UnitSwitch,
    server: SubscribedSnapshot<LlamaServer>,
}

impl ServerSamples {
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
        let mut sections = self
            .server
            .hover_card_with(vec![status_and_web_ui, available_models]);
        sections.extend(model_sections);
        sections
    }

    fn service_readiness(&self) -> ServiceReadiness {
        self.server
            .get()
            .map_or(ServiceReadiness::NotYetServing, |_| {
                ServiceReadiness::Serving
            })
    }

    fn generation_rate_hover_card(&self, rate: Frequency) -> Vec<Section> {
        self.server.hover_card_with(
            GenerationRate {
                rate,
                server: &self.server_label,
            }
            .hover_card(),
        )
    }

    fn slot_occupancy_hover_card(&self, server: &LlamaServer) -> Vec<Section> {
        self.server.hover_card_with(
            SlotOccupancy {
                slots: &server.slots,
                server: &self.server_label,
            }
            .hover_card(),
        )
    }

    fn context_fill_hover_card(&self, fill: &ContextFill) -> Vec<Section> {
        self.server.hover_card_with(fill.hover_card())
    }

    fn switch_hover_card(&self) -> Vec<Section> {
        self.switch.hover_card(self.service_readiness())
    }

    fn new(scope: SystemdUnitScope, discovered: LlamaServerUnit) -> Self {
        let unit_stem = discovered
            .unit
            .unit_name
            .trim_end_matches(".service")
            .to_owned();
        let server_label = match scope {
            SystemdUnitScope::UserSession => unit_stem,
            SystemdUnitScope::SystemWide => format!("system {unit_stem}"),
        };
        Self {
            switch: UnitSwitch::new(
                discovered.unit.clone(),
                UnitSwitchFace {
                    name: server_label.clone().into(),
                    ..SERVER_SWITCH
                },
            ),
            server_label,
            discovered,
            server: SubscribedSnapshot::default(),
        }
    }
}

pub struct ScopedLlamaServers {
    scope: SystemdUnitScope,
    services: SubscribedSnapshot<ServiceCommands>,
    servers: BTreeMap<String, ServerSamples>,
}

#[derive(Debug)]
pub enum ScopedServersMessage {
    Services(SnapshotDelivery<ServiceCommands>),
    Switch(String, UnitSwitchMessage),
    Server(String, SnapshotDelivery<LlamaServer>),
}

#[derive(Debug, Clone)]
pub enum ScopedServersInteraction {
    SwitchPressed(String),
}

impl ScopedLlamaServers {
    pub fn new(scope: SystemdUnitScope) -> Self {
        Self {
            scope,
            services: SubscribedSnapshot::default(),
            servers: BTreeMap::new(),
        }
    }

    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<ScopedServersMessage> {
        let systemd = OnBus {
            buses: buses.clone(),
            inputs: self.scope,
        };
        Subscription::batch(
            [
                snapshot_subscription::<ServiceCommands>(systemd)
                    .map(ScopedServersMessage::Services),
            ]
            .into_iter()
            .chain(self.servers.values().flat_map(|samples| {
                let unit = samples.discovered.unit.unit_name.clone();
                let server = OnBus {
                    buses: buses.clone(),
                    inputs: samples.discovered.clone(),
                };
                [
                    samples
                        .switch
                        .subscription(buses)
                        .with(unit.clone())
                        .map(|(unit, message)| ScopedServersMessage::Switch(unit, message)),
                    snapshot_subscription::<LlamaServer>(server)
                        .with(unit)
                        .map(|(unit, delivery)| ScopedServersMessage::Server(unit, delivery)),
                ]
            })),
        )
    }

    fn adopt_discovered(&mut self) {
        let mut previous = take(&mut self.servers);
        self.servers = self
            .services
            .get()
            .into_iter()
            .flat_map(|services| services.services.iter())
            .filter_map(|command| LlamaServerUnit::discovered(self.scope, command))
            .map(|discovered| {
                let samples = previous
                    .remove(&discovered.unit.unit_name)
                    .filter(|samples| samples.discovered == discovered)
                    .unwrap_or_else(|| ServerSamples::new(self.scope, discovered));
                (samples.discovered.unit.unit_name.clone(), samples)
            })
            .collect();
    }

    pub fn update(
        &mut self,
        message: ScopedServersMessage,
        clock: Clock,
    ) -> Task<ScopedServersMessage> {
        match message {
            ScopedServersMessage::Services(delivery) => {
                self.services.receive(delivery, clock);
                self.adopt_discovered();
                Task::none()
            }
            ScopedServersMessage::Switch(unit, message) => match self.servers.get_mut(&unit) {
                Some(samples) => samples
                    .switch
                    .update(message, clock)
                    .map(move |message| ScopedServersMessage::Switch(unit.clone(), message)),
                None => Task::none(),
            },
            ScopedServersMessage::Server(unit, delivery) => {
                if let Some(samples) = self.servers.get_mut(&unit) {
                    samples.server.receive(delivery, clock);
                }
                Task::none()
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: ScopedServersInteraction,
    ) -> Task<ScopedServersMessage> {
        match interaction {
            ScopedServersInteraction::SwitchPressed(unit) => match self.servers.get_mut(&unit) {
                Some(samples) => samples
                    .switch
                    .press()
                    .map(move |message| ScopedServersMessage::Switch(unit.clone(), message)),
                None => Task::none(),
            },
        }
    }

    pub fn resident_model(&self, unit: &str) -> Option<&LlamaModel> {
        self.servers.get(unit)?.server.get()?.resident_model()
    }

    pub fn indicators<'view>(
        &'view self,
        lift: fn(ScopedServersInteraction) -> LlamaServerInteraction,
        model_sections: impl Fn() -> Vec<Section> + Copy + 'view,
        model_card_sources: impl Fn(&str) -> Subscription<PanelMenusMessage> + Copy + 'view,
    ) -> impl Iterator<Item = GroupIndicator<'view>> + 'view {
        self.servers.values().flat_map(move |samples| {
            let unit = &samples.discovered.unit.unit_name;
            let server_label = samples.server_label.as_str();
            let mut rows = Vec::new();
            if samples.switch.activity() == Some(UnitActivity::Running)
                && let Some(server) = samples.server.get()
            {
                rows.push(
                    ServedModel {
                        server_snapshot: server,
                        server: server_label,
                    }
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        samples.model_hover_card(model_sections())
                    }))
                    .with_section_source::<LlamaModelProps>(move |_| model_card_sources(unit))
                    .with_section_source::<GgufModelCard>(move |_| model_card_sources(unit))
                    .with_section_source::<HuggingFaceModelCard>(move |_| model_card_sources(unit)),
                );
                let server_busy = server.busy_slots().next().is_some();
                if server_busy && let DecodeRate::Measured(rate) = server.generation_rate {
                    rows.push(
                        GenerationRate {
                            rate,
                            server: server_label,
                        }
                        .indicator()
                        .with_hover_card(Box::new(move |_| {
                            samples.generation_rate_hover_card(rate)
                        })),
                    );
                }
                if !server.slots.is_empty() {
                    rows.push(
                        SlotOccupancy {
                            slots: &server.slots,
                            server: server_label,
                        }
                        .indicator()
                        .with_hover_card(Box::new(move |_| {
                            samples.slot_occupancy_hover_card(server)
                        })),
                    );
                }
                if server_busy
                    && let Some(fill) = ContextFill::fullest_busy_slot(&server.slots, server_label)
                {
                    rows.push(fill.indicator().with_hover_card(Box::new(move |_| {
                        samples.context_fill_hover_card(&fill)
                    })));
                }
            }
            if let Some(switch_indicator) =
                samples.switch.switch_indicator(samples.service_readiness())
            {
                rows.push(
                    switch_indicator
                        .wired_switch_indicator(lift(ScopedServersInteraction::SwitchPressed(
                            unit.clone(),
                        )))
                        .with_hover_card(Box::new(move |_| samples.switch_hover_card())),
                );
            }
            rows
        })
    }
}
