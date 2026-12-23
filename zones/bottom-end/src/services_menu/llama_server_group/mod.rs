use std::sync::Arc;

use corredo::engagement::Engagement;
use sottomano_surfaces::{
    background_runtime::background_work::read_once_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCardSource, llama_server_slots::LlamaModelPropsSource,
    },
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCardSource,
};

mod context_fill;
mod generation_rate;
mod gguf_model_card_section;
mod llama_server_instance;
mod loaded_model;
mod scoped_servers;
mod server_switch;
mod slot_occupancy;

use std::borrow::Cow;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState,
    },
    toggle_control::SwitchPresses,
    unit_switch::UnitSwitchFace,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCard,
        llama_server_slots::{ChildInstance, LlamaModelProps, LlamaServer, ModelFileArgument},
    },
    systemd_units_journal::SystemdUnitScope,
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCard,
};
use sottomano_toml_config::Config;

use self::{
    llama_server_instance::LlamaServerInstance,
    loaded_model::LoadedModelCards,
    scoped_servers::{ScopedLlamaServers, ScopedServersMessage},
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
    pub model_cards: LoadedModelCards,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum LlamaServerMessage {
    User(ScopedServersMessage),
    System(ScopedServersMessage),
    ModelProps(Result<Arc<LlamaModelProps>, <LlamaModelPropsSource as Source>::SourceError>),
    GgufCard(Result<Arc<GgufModelCard>, <GgufModelCardSource as Source>::SourceError>),
    BaseModelCard(
        Result<Arc<HuggingFaceModelCard>, <HuggingFaceModelCardSource as Source>::SourceError>,
    ),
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
            model_cards: LoadedModelCards::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::LlamaServer,
            )),
        }
    }
}

impl LlamaServerGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LlamaServerMessage>> {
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
        placed: impl Fn(&IndicatorState, Element<'node, LlamaServerMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.user
            .placed_rows(
                config,
                clock,
                place,
                &self.model_cards,
                |row_state, element| placed(row_state, element.map(LlamaServerMessage::User)),
                &self.state,
            )
            .into_iter()
            .chain(self.system.placed_rows(
                config,
                clock,
                place,
                &self.model_cards,
                |row_state, element| placed(row_state, element.map(LlamaServerMessage::System)),
                &self.state,
            ))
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
                .update(
                    ScopedServersMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LlamaServerMessage::User),
            self.system
                .update(
                    ScopedServersMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(LlamaServerMessage::System),
        ])
    }

    fn model_card_feeds(&self, instance: &LlamaServerInstance) -> Subscription<LlamaServerMessage> {
        let Some(resident_model) = instance.server.get().and_then(LlamaServer::resident_model)
        else {
            return Subscription::none();
        };
        let props = match &resident_model.instance {
            ChildInstance::Listening(listening) => read_once_subscription(LlamaModelPropsSource {
                model_instance: listening.clone(),
            })
            .map(LlamaServerMessage::ModelProps),
            ChildInstance::NotListening => Subscription::none(),
        };
        let gguf = match &resident_model.model_file {
            ModelFileArgument::Given(model_file) => read_once_subscription(GgufModelCardSource {
                model_file: model_file.clone(),
            })
            .map(LlamaServerMessage::GgufCard),
            ModelFileArgument::NotGiven => Subscription::none(),
        };
        let base_model = match self
            .model_cards
            .gguf_card
            .get()
            .and_then(GgufModelCard::base_model_repository)
        {
            Some(repository) => read_once_subscription(HuggingFaceModelCardSource {
                repository: repository.to_owned(),
            })
            .map(LlamaServerMessage::BaseModelCard),
            None => Subscription::none(),
        };
        Subscription::batch([props, gguf, base_model])
    }
}

impl PanelNode for LlamaServerGroup {
    type Message = LlamaServerMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, LlamaServerMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, LlamaServerMessage> {
            IconGlyph::from(Phosphor::Robot(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Row::new())
                    .toggles(self.state.toggles(config)),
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
            DrawPlacement::Handle(_) => row![icon_view(config)].align_y(Alignment::Center).into(),
        }
    }

    fn update(
        &mut self,
        message: LlamaServerMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<LlamaServerMessage> {
        match message {
            LlamaServerMessage::User(message) => self
                .user
                .update(message, config, clock, &self.state)
                .map(LlamaServerMessage::User),
            LlamaServerMessage::System(message) => self
                .system
                .update(message, config, clock, &self.state)
                .map(LlamaServerMessage::System),
            LlamaServerMessage::ModelProps(delivery) => {
                self.model_cards.model_props.receive_read_once(delivery);
                NodeAction::None
            }
            LlamaServerMessage::GgufCard(delivery) => {
                self.model_cards.gguf_card.receive_read_once(delivery);
                match self
                    .model_cards
                    .gguf_card
                    .get()
                    .and_then(GgufModelCard::base_model_repository)
                {
                    Some(_) => self.model_cards.base_model_card.inputs_found(),
                    None => self.model_cards.base_model_card.inputs_missing(),
                }
                NodeAction::None
            }
            LlamaServerMessage::BaseModelCard(delivery) => {
                self.model_cards.base_model_card.receive_read_once(delivery);
                NodeAction::None
            }
            LlamaServerMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            LlamaServerMessage::State(message) => {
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
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<LlamaServerMessage> {
        let live = self
            .user
            .row_liveness(&self.state)
            .chain(self.system.row_liveness(&self.state))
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
            .filter(|instance| instance.served_model.state.liveness(&self.state) == Liveness::Open)
            .map(|instance| self.model_card_feeds(instance));
        Subscription::batch(
            [
                self.user
                    .subscription(config, &self.state)
                    .map(LlamaServerMessage::User),
                self.system
                    .subscription(config, &self.state)
                    .map(LlamaServerMessage::System),
            ]
            .into_iter()
            .chain(model_cards),
        )
    }
}

impl LlamaServerGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LlamaServer.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.user
            .card(row, config, &self.model_cards, clock, &self.state)
            .or_else(|| {
                self.system
                    .card(row, config, &self.model_cards, clock, &self.state)
            })
    }
}
