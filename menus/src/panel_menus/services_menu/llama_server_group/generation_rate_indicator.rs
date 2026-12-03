use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Frequency, frequency::hertz};

use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

pub struct GenerationRate<'view> {
    pub rate: Frequency,
    pub server: &'view str,
}

impl<'view> GenerationRate<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            format!("{} generation rate", self.server),
            Phosphor::Lightning(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{:.0} tok/s", self.rate.get::<hertz>())),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Throughput",
            dictionary_table([LabeledValue::new(
                "Decoding",
                Quantity::measured(self.rate.get::<hertz>(), DisplayUnit::TokensPerSecond, 0),
            )]),
        )]
    }
}
