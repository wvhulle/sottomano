use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::weather::open_meteo_pollen::{Allergen, AllergenConcentration};
use sottomano_toml_config::severity::{Crossing, SeverityLimits};
use uom::si::{f64::Ratio, ratio::ratio};

use super::{WeatherGroup, WeatherSource, refresh_online};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

struct ConcentrationThresholds {
    moderate: f64,
    high: f64,
    gauge_full_scale: f64,
}

impl ConcentrationThresholds {
    const fn recommended_for(allergen: Allergen) -> Self {
        match allergen {
            Allergen::Alder => ConcentrationThresholds {
                moderate: 10.0,
                high: 50.0,
                gauge_full_scale: 100.0,
            },
            Allergen::Birch => ConcentrationThresholds {
                moderate: 10.0,
                high: 45.0,
                gauge_full_scale: 100.0,
            },
            Allergen::Grass => ConcentrationThresholds {
                moderate: 20.0,
                high: 50.0,
                gauge_full_scale: 80.0,
            },
            Allergen::Mugwort => ConcentrationThresholds {
                moderate: 10.0,
                high: 30.0,
                gauge_full_scale: 50.0,
            },
            Allergen::Olive => ConcentrationThresholds {
                moderate: 50.0,
                high: 200.0,
                gauge_full_scale: 400.0,
            },
            Allergen::Ragweed => ConcentrationThresholds {
                moderate: 5.0,
                high: 20.0,
                gauge_full_scale: 50.0,
            },
        }
    }
}

pub fn allergen_indicator(concentration: &AllergenConcentration) -> GroupIndicator<'_> {
    let weight = Weight::Regular;
    let glyph: IconGlyph = match concentration.allergen {
        Allergen::Alder => Phosphor::Leaf(weight),
        Allergen::Birch => Phosphor::Tree(weight),
        Allergen::Grass => Phosphor::Plant(weight),
        Allergen::Mugwort => Phosphor::Clover(weight),
        Allergen::Olive => Phosphor::TreeEvergreen(weight),
        Allergen::Ragweed => Phosphor::Flower(weight),
    }
    .into();
    let thresholds = ConcentrationThresholds::recommended_for(concentration.allergen);
    let limits = SeverityLimits {
        warning: thresholds.moderate,
        critical: thresholds.high,
    };
    let fill = allergen_gauge_fill(concentration);
    GroupIndicator::glyph_only(concentration.allergen.name(), glyph)
        .with_alert(IndicatorAlert::crossing(
            concentration.allergen.name(),
            Crossing::AtOrAbove,
            &concentration.grains_per_cubic_metre,
            &limits,
            |grains| format!("{grains:.0} grains/m³"),
        ))
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| allergen_hover_card(concentration)))
}

fn allergen_gauge_fill(concentration: &AllergenConcentration) -> Ratio {
    let full_scale =
        ConcentrationThresholds::recommended_for(concentration.allergen).gauge_full_scale;
    let logarithmic_share = concentration.grains_per_cubic_metre.ln_1p() / full_scale.ln_1p();
    Ratio::new::<ratio>(logarithmic_share)
}

pub fn allergen_hover_card(concentration: &AllergenConcentration) -> Vec<Section> {
    vec![Section::new(
        "Now",
        dictionary_table([LabeledValue::new(
            concentration.allergen.name(),
            Quantity::measured(
                concentration.grains_per_cubic_metre,
                DisplayUnit::GrainsPerCubicMeter,
                1,
            ),
        )]),
    )]
}

pub(crate) const POLLEN_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::Flower(Weight::Regular));

impl WeatherGroup {
    pub(super) fn pollen_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.pollen
            .indicator_rows(
                |pollen| {
                    pollen
                        .airborne()
                        .map(|concentration| {
                            allergen_indicator(concentration).with_hover_card(Box::new(move |_| {
                                self.pollen
                                    .hover_card_with(allergen_hover_card(concentration))
                            }))
                        })
                        .collect()
                },
                POLLEN_FALLBACK_GLYPH,
            )
            .into_iter()
            .map(|pollen_row| pollen_row.refreshed_by(refresh_online(WeatherSource::Pollen)))
            .collect()
    }
}
