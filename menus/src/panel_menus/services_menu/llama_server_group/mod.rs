use sottomano_surfaces::{
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};
mod context_fill;
mod generation_rate;
mod gguf_model_card_sections;
pub mod huggingface_hub_sections;
mod loaded_model;
mod scoped_servers;
mod slot_occupancy;

use std::borrow::Cow;

use iced::{Subscription, Task};
use scoped_servers::{ScopedLlamaServers, ScopedServersInteraction, ScopedServersMessage};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCard,
        llama_server_slots::{ChildInstance, LlamaModelProps, ModelFileArgument},
    },
    system_protocol_clients::dbus_desktop_buses::{Bus, DesktopBuses},
    systemd_units_journal::SystemdUnitScope,
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCard,
};

use crate::group_indicators::{toggle_control::SwitchPresses, unit_switch::UnitSwitchFace};

const SERVER_SWITCH: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("llama-server"),
    icon: Phosphor::PlugsConnected(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start llama-server; models load on their first request",
        turning_off: "stop llama-server and free the memory its models hold",
    },
};
use sottomano_surfaces::background_runtime::background_work::snapshot_subscription;

use crate::{
    group_indicators::subscribed_snapshot::SubscribedSnapshot,
    panel_menus::{
        menu_routing::PanelMenusMessage,
        services_menu::llama_server_group::{
            gguf_model_card_sections::gguf_model_card_sections,
            huggingface_hub_sections::hugging_face_model_card_sections,
            loaded_model::llama_model_props_sections,
        },
    },
};

pub struct LlamaServerGroup {
    user: ScopedLlamaServers,
    system: ScopedLlamaServers,
    model_props: SubscribedSnapshot<LlamaModelProps>,
    gguf_card: SubscribedSnapshot<GgufModelCard>,
    base_model_card: SubscribedSnapshot<HuggingFaceModelCard>,
}

impl Default for LlamaServerGroup {
    fn default() -> Self {
        Self {
            user: ScopedLlamaServers::new(SystemdUnitScope::UserSession),
            system: ScopedLlamaServers::new(SystemdUnitScope::SystemWide),
            model_props: SubscribedSnapshot::default(),
            gguf_card: SubscribedSnapshot::default(),
            base_model_card: SubscribedSnapshot::default(),
        }
    }
}

#[derive(Debug)]
pub enum LlamaServerMessage {
    User(ScopedServersMessage),
    System(ScopedServersMessage),
    ModelPropsFetched(SnapshotDelivery<LlamaModelProps>),
    GgufCardRead(SnapshotDelivery<GgufModelCard>),
    BaseModelCardFetched(SnapshotDelivery<HuggingFaceModelCard>),
}

#[derive(Debug, Clone)]
pub enum LlamaServerInteraction {
    User(ScopedServersInteraction),
    System(ScopedServersInteraction),
}

impl LlamaServerGroup {
    pub fn subscription(&self, buses: &DesktopBuses) -> Subscription<LlamaServerMessage> {
        Subscription::batch([
            self.user.subscription(buses).map(LlamaServerMessage::User),
            self.system
                .subscription(buses)
                .map(LlamaServerMessage::System),
        ])
    }

    pub fn update(
        &mut self,
        message: LlamaServerMessage,
        clock: Clock,
    ) -> Task<LlamaServerMessage> {
        match message {
            LlamaServerMessage::User(message) => self
                .user
                .update(message, clock)
                .map(LlamaServerMessage::User),
            LlamaServerMessage::System(message) => self
                .system
                .update(message, clock)
                .map(LlamaServerMessage::System),
            LlamaServerMessage::ModelPropsFetched(delivery) => {
                self.model_props.receive(delivery, clock);
                Task::none()
            }
            LlamaServerMessage::GgufCardRead(delivery) => {
                self.gguf_card.receive(delivery, clock);
                Task::none()
            }
            LlamaServerMessage::BaseModelCardFetched(delivery) => {
                self.base_model_card.receive(delivery, clock);
                Task::none()
            }
        }
    }

    pub fn interact(&mut self, interaction: LlamaServerInteraction) -> Task<LlamaServerMessage> {
        match interaction {
            LlamaServerInteraction::User(scoped_interaction) => self
                .user
                .interact(scoped_interaction)
                .map(LlamaServerMessage::User),
            LlamaServerInteraction::System(scoped_interaction) => self
                .system
                .interact(scoped_interaction)
                .map(LlamaServerMessage::System),
        }
    }

    fn model_card_sources(&self, bus: Bus, unit: &str) -> Subscription<PanelMenusMessage> {
        let servers = match bus {
            Bus::Session => &self.user,
            Bus::System => &self.system,
        };
        let Some(resident_model) = servers.resident_model(unit) else {
            return Subscription::none();
        };
        let props = match &resident_model.instance {
            ChildInstance::Listening(instance) => {
                snapshot_subscription::<LlamaModelProps>(instance.clone())
                    .map(LlamaServerMessage::ModelPropsFetched)
            }
            ChildInstance::NotListening => Subscription::none(),
        };
        let gguf = match &resident_model.model_file {
            ModelFileArgument::Given(model_file) => {
                snapshot_subscription::<GgufModelCard>(model_file.clone())
                    .map(LlamaServerMessage::GgufCardRead)
            }
            ModelFileArgument::NotGiven => Subscription::none(),
        };
        let base_model = self
            .gguf_card
            .get()
            .and_then(GgufModelCard::base_model_repository)
            .map_or_else(Subscription::none, |repository| {
                snapshot_subscription::<HuggingFaceModelCard>(repository.to_owned())
                    .map(LlamaServerMessage::BaseModelCardFetched)
            });
        Subscription::batch([props, gguf, base_model]).map(PanelMenusMessage::from)
    }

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
}

impl<'model> PanelNode<'model> for &'model LlamaServerGroup {
    type Message = LlamaServerMessage;
    type Interaction = LlamaServerInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LlamaServer.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Robot(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let llama = *self;
        llama
            .user
            .nodes(
                LlamaServerInteraction::User,
                move || llama.model_sections(),
                move |unit| llama.model_card_sources(Bus::Session, unit),
            )
            .chain(llama.system.nodes(
                LlamaServerInteraction::System,
                move || llama.model_sections(),
                move |unit| llama.model_card_sources(Bus::System, unit),
            ))
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model LlamaServerGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::LlamaServer)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::LlamaServer.title()),
            status: StatusLook::default(),
        })
    }
}
