use std::time::Duration;

use notulist_client::DictationEngine;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_toml_config::severity::Severity;

use super::{VoiceDictationGroup, VoiceDictationSource};
use crate::group_indicators::group_indicator::GroupIndicator;

fn runtime_configuration_rows(engine: &DictationEngine) -> impl Iterator<Item = LabeledValue> {
    [
        Some(engine.inference_threads)
            .filter(|threads| *threads > 0)
            .map(Quantity::count)
            .map(|thread_count| LabeledValue::new("Threads", thread_count)),
        Some(LabeledValue::new(
            "Flash attention",
            if engine.flash_attention { "on" } else { "off" },
        )),
        Some(engine.retranscribe_interval_secs)
            .filter(|interval_secs| interval_secs.is_finite() && *interval_secs > 0.0)
            .map(|interval_secs| ValueCell::Duration(Duration::from_secs_f64(interval_secs)))
            .map(|retranscribe_interval| {
                LabeledValue::new("Re-transcribe every", retranscribe_interval)
            }),
        Some(engine.sample_rate_hz)
            .filter(|sample_rate| *sample_rate > 0)
            .map(|sample_rate| Quantity::measured(f64::from(sample_rate), DisplayUnit::Hertz, 0))
            .map(|sample_rate| LabeledValue::new("Sample rate", sample_rate)),
    ]
    .into_iter()
    .flatten()
}

pub fn runtime_configuration_indicator(engine: &DictationEngine) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        "Runtime configuration",
        Phosphor::SlidersHorizontal(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    )
    .with_hover_card(Box::new(move |_| runtime_configuration_hover_card(engine)))
}

pub fn runtime_configuration_hover_card(engine: &DictationEngine) -> Vec<Section> {
    vec![Section::new(
        "Settings",
        dictionary_table(runtime_configuration_rows(engine)),
    )]
}

impl VoiceDictationGroup {
    pub(super) fn runtime_configuration_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.loaded_engine()
            .map(|loaded| {
                runtime_configuration_indicator(loaded)
                    .with_hover_card(Box::new(move |_| {
                        self.engine
                            .hover_card_with(runtime_configuration_hover_card(loaded))
                    }))
                    .refreshed_by(Self::refreshed_from(VoiceDictationSource::Engine))
            })
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_rows_leave_out_unset_threads_and_interval() {
        let engine = DictationEngine {
            flash_attention: true,
            sample_rate_hz: 16_000,
            ..DictationEngine::default()
        };
        let keys: Vec<ValueCell> = runtime_configuration_rows(&engine)
            .map(|row| row.key.clone())
            .collect();
        assert_eq!(
            keys,
            ["Flash attention", "Sample rate"]
                .map(ValueCell::from)
                .to_vec()
        );
    }

    #[test]
    fn configured_threads_and_interval_are_typed_cells() {
        let engine = DictationEngine {
            inference_threads: 8,
            retranscribe_interval_secs: 0.5,
            ..DictationEngine::default()
        };
        let values: Vec<ValueCell> = runtime_configuration_rows(&engine)
            .map(|row| row.value().clone())
            .collect();
        assert_eq!(
            values,
            [
                ValueCell::Quantity(Quantity::count(8_u32)),
                ValueCell::from("off"),
                ValueCell::Duration(Duration::from_millis(500)),
            ]
            .to_vec()
        );
    }
}
