use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::weather::open_meteo_pollen::{Allergen, AllergenConcentration};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, SeverityLimits},
};
use uom::si::{f64::Ratio, ratio::ratio};

use super::{WeatherGroup, WeatherSource, refresh_online};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::agenda_menu::weather_group::{Pollen, WeatherInteraction, WeatherMessage},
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

fn allergen_glyph(concentration: &AllergenConcentration) -> IconGlyph {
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
    glyph
}

fn allergen_limits(concentration: &AllergenConcentration) -> SeverityLimits<f64> {
    let thresholds = ConcentrationThresholds::recommended_for(concentration.allergen);

    SeverityLimits {
        warning: thresholds.moderate,
        critical: thresholds.high,
    }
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

pub struct AllergenLevel<'model> {
    pub weather: &'model WeatherGroup,
    pub concentration: &'model AllergenConcentration,
}

impl<'model> PanelNode<'model> for AllergenLevel<'model> {
    type Message = WeatherMessage;
    type Interaction = WeatherInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.concentration.allergen.name())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(allergen_glyph(self.concentration))
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.weather
            .pollen
            .hover_card_with(allergen_hover_card(self.concentration))
    }
}

impl<'model> Indicator<'model> for AllergenLevel<'model> {
    type Reading = Pollen;

    fn reading(&self) -> Held<'model, Pollen> {
        Held::from(&self.weather.pollen)
    }

    fn readout(
        &self,
        _pollen: &'model Pollen,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let fill = allergen_gauge_fill(self.concentration);
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _pollen: &'model Pollen,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::crossing(
            self.concentration.allergen.name(),
            Crossing::AtOrAbove,
            &self.concentration.grains_per_cubic_metre,
            &allergen_limits(self.concentration),
            |grains| format!("{grains:.0} grains/m³"),
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<WeatherMessage, WeatherInteraction> {
        Refresh::Interaction(refresh_online(WeatherSource::Pollen))
    }
}
