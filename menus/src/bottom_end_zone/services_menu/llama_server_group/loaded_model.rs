use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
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
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    LlamaModel, LlamaModelProps, LlamaModelStatus, LlamaServer,
};
use sottomano_toml_config::Config;

use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode, PlacedReading,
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

pub fn llama_model_props_sections(llama_model_props: &LlamaModelProps) -> Vec<Section> {
    let modalities = [
        ("text", true),
        ("vision", llama_model_props.modalities.vision),
        ("audio", llama_model_props.modalities.audio),
    ]
    .into_iter()
    .filter_map(|(modality, supported)| supported.then_some(modality))
    .collect::<Vec<_>>()
    .join(", ");
    vec![Section::new(
        "Configuration",
        dictionary_table([
            LabeledValue::new("File", ValueCell::Path(llama_model_props.path.clone())),
            LabeledValue::new("Quantization", llama_model_props.quantization.clone()),
            LabeledValue::new("Slots", Quantity::count(llama_model_props.total_slots)),
            LabeledValue::new("Input", modalities),
            LabeledValue::new("Build", llama_model_props.build.clone()),
        ]),
    )]
}

pub struct ServedModelRow {
    pub title: String,
    pub state: IndicatorState,
}

impl ServedModelRow {
    pub fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }
}

impl PanelNode for ServedModelRow {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, LlamaServer>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, LlamaServer>,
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

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}
