use notulist_client::DictationEngine;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
};

use crate::top_end_zone::media_menu::voice_dictation_group::speech_model::non_empty;

const ONNX_RUNTIME_NAME: &str = "ONNX Runtime";

#[must_use]
pub fn idle_runtime_glyph() -> IconGlyph {
    Phosphor::Engine(Weight::Regular).into()
}

#[must_use]
pub fn speech_runtime_glyph(engine: &DictationEngine) -> IconGlyph {
    if engine.inference_runtime == ONNX_RUNTIME_NAME {
        SimpleIcon::ONNX.into()
    } else {
        idle_runtime_glyph()
    }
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
