use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    LlamaModel, LlamaModelProps, LlamaModelStatus, LlamaServer,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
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

pub struct ServedModel<'view> {
    pub server_snapshot: &'view LlamaServer,
    pub server: &'view str,
}

impl ServedModel<'_> {}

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

impl<'model> PanelNode<'model> for ServedModel<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(format!("{} loaded model", self.server)))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Brain(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let (_label, state) = match self.server_snapshot.resident_model() {
            Some(resident) if !resident.id.is_empty() => (
                ReadoutLabel::Labeled(resident.id.clone()),
                llama_model_state(resident),
            ),
            Some(resident) => (ReadoutLabel::Unlabeled, llama_model_state(resident)),
            None => (
                ReadoutLabel::Unlabeled,
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            ),
        };
        let status_look: StatusLook = state;
        status_look
    }
}

impl<'model> Indicator<'model> for ServedModel<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let (label, _state) = match self.server_snapshot.resident_model() {
            Some(resident) if !resident.id.is_empty() => (
                ReadoutLabel::Labeled(resident.id.clone()),
                llama_model_state(resident),
            ),
            Some(resident) => (ReadoutLabel::Unlabeled, llama_model_state(resident)),
            None => (
                ReadoutLabel::Unlabeled,
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            ),
        };
        IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
