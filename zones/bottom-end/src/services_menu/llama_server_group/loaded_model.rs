use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
    },
    huggingface_hub_sections::hugging_face_model_card_section,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::llama_server_indicators::LlamaServerKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    Source,
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCardSource,
        llama_server_slots::{
            AvailableLlamaModels, LlamaModel, LlamaModelProps, LlamaModelPropsSource,
            LlamaModelStatus, LlamaServer, LlamaServerSource,
        },
    },
    systemd_units_journal::ScopedSystemdUnit,
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCardSource,
};
use sottomano_toml_config::Config;

use super::{
    LlamaServerGroup, ServerSwitchPressed, gguf_model_card_section::gguf_model_card_section,
    server_readings::LlamaServerReadings,
};

pub(super) fn llama_model_status_cell(status: LlamaModelStatus) -> ValueCell {
    ValueCell::from(match status {
        LlamaModelStatus::Downloading => "downloading",
        LlamaModelStatus::Downloaded => "downloaded",
        LlamaModelStatus::Unloaded => "unloaded",
        LlamaModelStatus::Loading => "loading",
        LlamaModelStatus::Loaded => "loaded",
        LlamaModelStatus::Sleeping => "sleeping",
    })
}

pub fn llama_model_state(model: &LlamaModel) -> StatusLook {
    match model.status {
        LlamaModelStatus::Loading | LlamaModelStatus::Downloading => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        LlamaModelStatus::Sleeping | LlamaModelStatus::Unloaded | LlamaModelStatus::Downloaded => {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
        LlamaModelStatus::Loaded => StatusLook::default(),
    }
}

pub fn llama_model_props_section(llama_model_props: &LlamaModelProps) -> SectionBody {
    let modalities = [
        ("text", true),
        ("vision", llama_model_props.modalities.vision),
        ("audio", llama_model_props.modalities.audio),
    ]
    .into_iter()
    .filter_map(|(modality, supported)| supported.then_some(modality))
    .collect::<Vec<_>>()
    .join(", ");
    SectionBody::from(dictionary_table([
        LabeledValue::new("File", ValueCell::Path(llama_model_props.path.clone())),
        LabeledValue::new("Quantization", llama_model_props.quantization.clone()),
        LabeledValue::new("Slots", Quantity::count(llama_model_props.total_slots)),
        LabeledValue::new("Input", modalities),
        LabeledValue::new("Build", llama_model_props.build.clone()),
    ]))
}

fn available_models_section(server: &LlamaServer) -> SectionBody {
    let available = AvailableLlamaModels::from(server);
    if available.models.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no other models listed".into()),
        };
    }
    SectionBody::from(dictionary_table(available.models.iter().map(|model| {
        LabeledValue::new(model.id.clone(), llama_model_status_cell(model.status))
    })))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadedModelSection {
    Server,
    AvailableModels,
    ModelProps,
    GgufCard,
    BaseModelCard,
}

pub struct LoadedModel {
    pub state: ChildState,
    pub title: String,
    pub unit: ScopedSystemdUnit,
    pub sections: BTreeMap<LoadedModelSection, SectionNode<LoadedModel>>,
}

impl LoadedModel {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Brain(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<LoadedModelSection, SectionNode<LoadedModel>> {
        BTreeMap::from([
            (
                LoadedModelSection::Server,
                SectionNode::<LoadedModel>::listed(
                    LlamaServerSource::NAME,
                    |node, input, _config, _clock| {
                        let endpoint = &input.servers[&node.unit].discovered.endpoint;
                        input.servers[&node.unit].server.section(|server| {
                            SectionBody::from(dictionary_table(
                                server
                                    .resident_model()
                                    .map(|model| {
                                        LabeledValue::new(
                                            "Status",
                                            llama_model_status_cell(model.status),
                                        )
                                    })
                                    .into_iter()
                                    .chain([LabeledValue::new(
                                        "Web UI",
                                        ValueCell::Link {
                                            label: endpoint.clone(),
                                            url: endpoint.clone(),
                                        },
                                    )]),
                            ))
                        })
                    },
                ),
            ),
            (
                LoadedModelSection::AvailableModels,
                SectionNode::<LoadedModel>::listed(
                    "Available models",
                    |node, input, _config, _clock| {
                        input.servers[&node.unit]
                            .server
                            .section(available_models_section)
                    },
                ),
            ),
            (
                LoadedModelSection::ModelProps,
                SectionNode::<LoadedModel>::listed(
                    LlamaModelPropsSource::NAME,
                    |_node, input, _config, _clock| {
                        input
                            .model_cards
                            .model_props
                            .section(llama_model_props_section)
                    },
                ),
            ),
            (
                LoadedModelSection::GgufCard,
                SectionNode::<LoadedModel>::listed(
                    GgufModelCardSource::NAME,
                    |_node, input, _config, _clock| {
                        input.model_cards.gguf_card.section(gguf_model_card_section)
                    },
                ),
            ),
            (
                LoadedModelSection::BaseModelCard,
                SectionNode::<LoadedModel>::listed(
                    HuggingFaceModelCardSource::NAME,
                    |_node, input, _config, _clock| {
                        input
                            .model_cards
                            .base_model_card
                            .section(hugging_face_model_card_section)
                    },
                ),
            ),
        ])
    }
}

impl From<&LlamaServerKey> for LoadedModel {
    fn from(key: &LlamaServerKey) -> Self {
        Self {
            state: ChildState::default(),
            title: key.to_string(),
            unit: key.unit.clone(),
            sections: Self::listed_sections(),
        }
    }
}

impl Display for LoadedModel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl Index<LoadedModelSection> for LoadedModel {
    type Output = SectionNode<LoadedModel>;

    fn index(&self, section: LoadedModelSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for LoadedModel {
    type ChildKey = LoadedModelSection;
    type Child = SectionNode<LoadedModel>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = ServerSwitchPressed;

    fn child_keys(&self) -> impl Iterator<Item = LoadedModelSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LlamaServerGroup> for LoadedModel {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LlamaServerReadings, _clock: Clock) -> Presence {
        match input.servers[&self.unit].running_server() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ServerSwitchPressed> {
        let look = match input.servers[&self.unit]
            .server
            .get()
            .and_then(LlamaServer::resident_model)
        {
            Some(resident) => llama_model_state(resident),
            None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }

    fn value<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ServerSwitchPressed> {
        let Some(server) = input.servers[&self.unit].server.get() else {
            return ControlledValue::Absent;
        };
        match server.resident_model() {
            Some(resident) if !resident.id.is_empty() => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, resident.id.as_str())
                    .style(llama_model_state(resident).text_style())
                    .into(),
            ),
            Some(_) | None => ControlledValue::Absent,
        }
    }
}
