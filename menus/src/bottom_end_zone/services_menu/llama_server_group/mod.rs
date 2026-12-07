use corredo::engagement::Engagement;
use sottomano_surfaces::background_runtime::background_work::snapshot_subscription;

use crate::group_indicators::node_tree::HoverCarded;
mod context_fill;
mod generation_rate;
mod gguf_model_card_sections;
pub mod huggingface_hub_sections;
mod llama_server_instance;
mod loaded_model;
mod scoped_servers;
mod server_switch;
mod slot_occupancy;

use std::borrow::Cow;

use corredo::{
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
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch,
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCard,
        llama_server_slots::{ChildInstance, LlamaModelProps, LlamaServer, ModelFileArgument},
    },
    systemd_units_journal::SystemdUnitScope,
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCard,
};
use sottomano_toml_config::Config;

use self::{
    gguf_model_card_sections::gguf_model_card_sections,
    huggingface_hub_sections::hugging_face_model_card_sections,
    llama_server_instance::LlamaServerInstance,
    loaded_model::llama_model_props_sections,
    scoped_servers::{ScopedLlamaServers, ScopedServersMessage},
};
use crate::group_indicators::{
    node_tree::{
        GroupState, IndicatorState, Liveness, NodeAction, NodeCard, NodePlace, NodeStateMessage,
        PanelItem, PanelNode, PinState,
    },
    subscribed_snapshot::SubscribedSnapshot,
    toggle_control::SwitchPresses,
    unit_switch::UnitSwitchFace,
};

const SERVER_SWITCH: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("llama-server"),
    icon: Phosphor::PlugsConnected(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start llama-server; models load on their first request",
        turning_off: "stop llama-server and free the memory its models hold",
    },
};

pub struct LlamaServerGroup {
    pub user: ScopedLlamaServers,
    pub system: ScopedLlamaServers,
    pub model_props: SubscribedSnapshot<LlamaModelProps>,
    pub gguf_card: SubscribedSnapshot<GgufModelCard>,
    pub base_model_card: SubscribedSnapshot<HuggingFaceModelCard>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum LlamaServerMessage {
    User(ScopedServersMessage),
    System(ScopedServersMessage),
    ModelProps(SnapshotFetch<LlamaModelProps>),
    GgufCard(SnapshotFetch<GgufModelCard>),
    BaseModelCard(SnapshotFetch<HuggingFaceModelCard>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LlamaServerMessage {
    fn from(message: NodeStateMessage) -> Self {
        LlamaServerMessage::State(message)
    }
}

impl Default for LlamaServerGroup {
    fn default() -> Self {
        Self {
            user: ScopedLlamaServers::new(
                SystemdUnitScope::UserSession,
                IndicatorGroupIdentity::sole(IndicatorGroupFamily::LlamaServer),
            ),
            system: ScopedLlamaServers::new(
                SystemdUnitScope::SystemWide,
                IndicatorGroupIdentity::sole(IndicatorGroupFamily::LlamaServer),
            ),
            model_props: SubscribedSnapshot::default(),
            gguf_card: SubscribedSnapshot::default(),
            base_model_card: SubscribedSnapshot::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::LlamaServer,
            )),
        }
    }
}

impl LlamaServerGroup {
    fn model_sections(&self) -> Vec<Section> {
        [
            self.model_props
                .sections_described_by(llama_model_props_sections),
            self.gguf_card
                .sections_described_by(gguf_model_card_sections),
            self.base_model_card
                .sections_described_by(hugging_face_model_card_sections),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LlamaServerMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        placed: impl Fn(&IndicatorState, Element<'node, LlamaServerMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.user
            .placed_rows(config, clock, place, |row_state, element| {
                placed(row_state, element.map(LlamaServerMessage::User))
            })
            .into_iter()
            .chain(
                self.system
                    .placed_rows(config, clock, place, |row_state, element| {
                        placed(row_state, element.map(LlamaServerMessage::System))
                    }),
            )
            .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LlamaServerMessage> {
        NodeAction::Batch(vec![
            self.user
                .update(ScopedServersMessage::State(message.clone()), config, clock)
                .map(LlamaServerMessage::User),
            self.system
                .update(ScopedServersMessage::State(message.clone()), config, clock)
                .map(LlamaServerMessage::System),
        ])
    }

    fn model_card_feeds(&self, instance: &LlamaServerInstance) -> Subscription<LlamaServerMessage> {
        let Some(resident_model) = instance.server.get().and_then(LlamaServer::resident_model)
        else {
            return Subscription::none();
        };
        let props = match &resident_model.instance {
            ChildInstance::Listening(listening) => {
                snapshot_subscription::<LlamaModelProps>(listening.clone())
                    .map(LlamaServerMessage::ModelProps)
            }
            ChildInstance::NotListening => Subscription::none(),
        };
        let gguf = match &resident_model.model_file {
            ModelFileArgument::Given(model_file) => {
                snapshot_subscription::<GgufModelCard>(model_file.clone())
                    .map(LlamaServerMessage::GgufCard)
            }
            ModelFileArgument::NotGiven => Subscription::none(),
        };
        let base_model = match self
            .gguf_card
            .get()
            .and_then(GgufModelCard::base_model_repository)
        {
            Some(repository) => {
                snapshot_subscription::<HuggingFaceModelCard>(repository.to_owned())
                    .map(LlamaServerMessage::BaseModelCard)
            }
            None => Subscription::none(),
        };
        Subscription::batch([props, gguf, base_model])
    }
}

impl PanelNode for LlamaServerGroup {
    type Message = LlamaServerMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, LlamaServerMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, LlamaServerMessage> {
            IconGlyph::from(Phosphor::Robot(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Row::new())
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
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![icon_view(config)].align_y(Alignment::Center).into(),
        }
    }

    fn update(
        &mut self,
        message: LlamaServerMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<LlamaServerMessage> {
        match message {
            LlamaServerMessage::User(message) => self
                .user
                .update(message, config, clock)
                .map(LlamaServerMessage::User),
            LlamaServerMessage::System(message) => self
                .system
                .update(message, config, clock)
                .map(LlamaServerMessage::System),
            LlamaServerMessage::ModelProps(delivery) => {
                self.model_props.receive(delivery, clock);
                NodeAction::None
            }
            LlamaServerMessage::GgufCard(delivery) => {
                self.gguf_card.receive(delivery, clock);
                NodeAction::None
            }
            LlamaServerMessage::BaseModelCard(delivery) => {
                self.base_model_card.receive(delivery, clock);
                NodeAction::None
            }
            LlamaServerMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            LlamaServerMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<LlamaServerMessage> {
        let live = self
            .user
            .row_liveness()
            .chain(self.system.row_liveness())
            .chain([self.state.liveness()])
            .any(|liveness| liveness != Liveness::Closed);
        if !live {
            return Subscription::none();
        }
        let model_cards = self
            .user
            .servers
            .values()
            .chain(self.system.servers.values())
            .filter(|instance| instance.served_model.state.liveness() == Liveness::Open)
            .map(|instance| self.model_card_feeds(instance));
        Subscription::batch(
            [
                self.user.subscription(config).map(LlamaServerMessage::User),
                self.system
                    .subscription(config)
                    .map(LlamaServerMessage::System),
            ]
            .into_iter()
            .chain(model_cards),
        )
    }
}

impl HoverCarded for LlamaServerGroup {
    type CardInput<'input> = &'input NodeName;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LlamaServer.title())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row: &'node NodeName,
    ) -> NodeCard {
        self.user
            .card(row, config, || self.model_sections(), clock)
            .or_else(|| {
                self.system
                    .card(row, config, || self.model_sections(), clock)
            })
            .unwrap_or_default()
    }
}
