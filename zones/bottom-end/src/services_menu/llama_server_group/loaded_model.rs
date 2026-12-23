use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
    huggingface_hub_sections::hugging_face_model_card_section,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    ai_usage_spend::{
        gguf_header_model_card::GgufModelCardSource,
        llama_server_slots::{
            AvailableLlamaModels, LlamaModel, LlamaModelProps, LlamaModelPropsSource,
            LlamaModelStatus, LlamaServer, LlamaServerSource,
        },
    },
    voice_dictation_input::huggingface_model_card::HuggingFaceModelCardSource,
};
use sottomano_toml_config::Config;

use super::gguf_model_card_section::gguf_model_card_section;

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

pub struct ServedModelRow {
    pub title: String,
    pub state: IndicatorState,
}

#[derive(Default)]
pub struct LoadedModelCards {
    pub model_props: LatestSourceValue<LlamaModelPropsSource>,
    pub gguf_card: LatestSourceValue<GgufModelCardSource>,
    pub base_model_card: LatestSourceValue<HuggingFaceModelCardSource>,
}

impl LoadedModelCards {
    pub fn sections(&self) -> Vec<Section> {
        vec![
            self.model_props.section(llama_model_props_section),
            self.gguf_card.section(gguf_model_card_section),
            self.base_model_card
                .section(hugging_face_model_card_section),
        ]
    }
}

#[derive(Clone, Copy)]
pub struct ServedModelFromParent<'parent> {
    pub server: &'parent LlamaServer,
    pub server_snapshot: &'parent LatestSourceValue<LlamaServerSource>,
    pub endpoint: &'parent str,
    pub model_cards: &'parent LoadedModelCards,
}

impl PanelNode for ServedModelRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ServedModelFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            server: &'node LlamaServer,
        ) -> Element<'node, NodeStateMessage> {
            match server.resident_model() {
                Some(resident) if !resident.id.is_empty() => {
                    panel_text(&config.theme.font, resident.id.as_str())
                        .style(llama_model_state(resident).text_style())
                        .into()
                }
                Some(_) | None => Space::new().into(),
            }
        }

        fn icon_view<'node>(
            config: &Config,
            server: &LlamaServer,
        ) -> Element<'node, NodeStateMessage> {
            let look = match server.resident_model() {
                Some(resident) => llama_model_state(resident),
                None => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            };
            status_glyph(
                Phosphor::Brain(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, from_parent.server))
                    .value(value_view(config, from_parent.server))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent.server))
                .value(value_view(config, from_parent.server))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.server),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for ServedModelRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let endpoint = from_parent.endpoint;
        self.gestures(config, from_parent).hover_card(
            [
                from_parent.server_snapshot.section(|server| {
                    SectionBody::from(dictionary_table(
                        server
                            .resident_model()
                            .map(|model| {
                                LabeledValue::new("Status", llama_model_status_cell(model.status))
                            })
                            .into_iter()
                            .chain([LabeledValue::new(
                                "Web UI",
                                ValueCell::Link {
                                    label: endpoint.to_owned(),
                                    url: endpoint.to_owned(),
                                },
                            )]),
                    ))
                }),
                from_parent.server_snapshot.titled_section(
                    "Available models",
                    |server_snapshot_value| {
                        let available = &AvailableLlamaModels::from(server_snapshot_value);
                        {
                            if available.models.is_empty() {
                                return SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Paragraph(
                                        "no other models listed".into(),
                                    ),
                                };
                            }
                            SectionBody::from(dictionary_table(available.models.iter().map(
                                |model| {
                                    LabeledValue::new(
                                        model.id.clone(),
                                        llama_model_status_cell(model.status),
                                    )
                                },
                            )))
                        }
                    },
                ),
            ]
            .into_iter()
            .chain(from_parent.model_cards.sections()),
        )
    }
}
