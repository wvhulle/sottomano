use notulist_dictation_proxy::DictationEngine;
use sottomano_surfaces::{
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
};

use crate::media_menu::voice_dictation_group::speech_model::non_empty;

const ONNX_RUNTIME_NAME: &str = "ONNX Runtime";

#[must_use]
pub fn speech_runtime_brand(engine: &DictationEngine) -> Option<SimpleIcon> {
    (engine.inference_runtime == ONNX_RUNTIME_NAME).then_some(SimpleIcon::ONNX)
}

#[must_use]
pub fn speech_runtime_section(engine: &DictationEngine) -> SectionBody {
    let runtime_rows: Vec<LabeledValue> = [
        non_empty(&engine.inference_runtime)
            .map(|inference_runtime| LabeledValue::new("Runtime", inference_runtime)),
        non_empty(&engine.inference_runtime_version)
            .map(|runtime_version| LabeledValue::new("Version", runtime_version)),
    ]
    .into_iter()
    .flatten()
    .collect();
    if runtime_rows.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("the engine reports no runtime".into()),
        };
    }
    SectionBody::from(dictionary_table(runtime_rows))
}
