use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    weather::open_meteo_pollen::{Allergen, AllergenConcentration, PollenForecastSource},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::{f64::Ratio, ratio::ratio};

use crate::agenda_menu::weather_group::{
    WeatherGroup, WeatherIndicatorMessage, WeatherInput, presence_once_located,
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

fn allergen_glyph(allergen: Allergen) -> IconGlyph {
    let weight = Weight::Regular;
    let glyph: IconGlyph = match allergen {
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

pub fn allergen_section(concentration: &AllergenConcentration) -> SectionBody {
    SectionBody::from(dictionary_table([LabeledValue::new(
        concentration.allergen.name(),
        Quantity::measured(
            concentration.grains_per_cubic_metre,
            DisplayUnit::GrainsPerCubicMeter,
            1,
        ),
    )]))
}

pub const POLLEN_FALLBACK_GLYPH: IconGlyph = IconGlyph::Phosphor(Phosphor::Flower(Weight::Regular));

fn allergen_severity(concentration: &AllergenConcentration) -> Severity {
    Crossing::AtOrAbove.severity(
        &concentration.grains_per_cubic_metre,
        &allergen_limits(concentration),
    )
}

pub struct AllergenLevel {
    pub state: ChildState,
    pub allergen: Allergen,
    pub sections: BTreeMap<AllergenLevelSection, SectionNode<AllergenLevel>>,
}

impl AllergenLevel {
    fn concentration<'pollen>(
        &self,
        pollen: &'pollen LatestSourceValue<PollenForecastSource>,
    ) -> Option<&'pollen AllergenConcentration> {
        pollen
            .get()?
            .airborne()
            .find(|concentration| concentration.allergen == self.allergen)
    }

    fn look(&self, pollen: &LatestSourceValue<PollenForecastSource>) -> StatusLook {
        StatusLook {
            severity: match self.concentration(pollen) {
                Some(concentration) => allergen_severity(concentration),
                None => Severity::Normal,
            },
            ..StatusLook::default()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AllergenLevelSection {
    Concentration,
}

impl From<Allergen> for AllergenLevel {
    fn from(allergen: Allergen) -> Self {
        Self {
            state: ChildState::default(),
            allergen,
            sections: BTreeMap::from([(
                AllergenLevelSection::Concentration,
                SectionNode::<AllergenLevel>::listed(
                    PollenForecastSource::NAME,
                    |node, input, _config, _clock| {
                        input
                            .pollen
                            .section(|_| match node.concentration(input.pollen) {
                                Some(concentration) => allergen_section(concentration),
                                None => SectionBody {
                                    caption: Caption::Uncaptioned,
                                    content: SectionContent::Paragraph(
                                        "not in the air today".into(),
                                    ),
                                },
                            })
                    },
                ),
            )]),
        }
    }
}

impl Display for AllergenLevel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.allergen.name())
    }
}

impl Index<AllergenLevelSection> for AllergenLevel {
    type Output = SectionNode<AllergenLevel>;

    fn index(&self, section: AllergenLevelSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AllergenLevel {
    type ChildKey = AllergenLevelSection;
    type Child = SectionNode<AllergenLevel>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = AllergenLevelSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WeatherGroup> for AllergenLevel {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WeatherInput<'_>, _clock: Clock) -> Presence {
        match self.concentration(input.pollen) {
            Some(_) => presence_once_located(input, Presence::Listed),
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        input: WeatherInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        status_glyph(
            allergen_glyph(self.allergen),
            self.state
                .indicator()
                .recovery
                .shown_look(self.look(input.pollen), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: WeatherInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        let shown_look = self
            .state
            .indicator()
            .recovery
            .shown_look(self.look(input.pollen), clock);
        ControlledValue::Uncontrolled(NodeValue::from(input.pollen).view(config, move |_| {
            match self.concentration(input.pollen) {
                Some(concentration) => Gauge::new(
                    allergen_gauge_fill(concentration),
                    shown_look,
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                None => Space::new().into(),
            }
        }))
    }

    fn reading_changed(
        &mut self,
        input: WeatherInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<WeatherIndicatorMessage>> {
        match self.concentration(input.pollen) {
            Some(concentration) => {
                self.state
                    .indicator_mut()
                    .observed(allergen_severity(concentration), config, clock)
            }
            None => NodeAction::None,
        }
    }
}

pub struct PollenSource {
    pub state: ChildState,
    pub sections: BTreeMap<PollenSourceSection, SectionNode<PollenSource>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PollenSourceSection {
    Pollen,
}

impl Default for PollenSource {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                PollenSourceSection::Pollen,
                SectionNode::<PollenSource>::listed(
                    PollenForecastSource::NAME,
                    |_node, input, _config, _clock| {
                        input.pollen.section(|pollen_reading| {
                            SectionBody::from(dictionary_table([LabeledValue::new(
                                "Allergens in the air",
                                Quantity::count(pollen_reading.airborne().count()),
                            )]))
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for PollenSource {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(PollenForecastSource::NAME)
    }
}

impl Index<PollenSourceSection> for PollenSource {
    type Output = SectionNode<PollenSource>;

    fn index(&self, section: PollenSourceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for PollenSource {
    type ChildKey = PollenSourceSection;
    type Child = SectionNode<PollenSource>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = PollenSourceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WeatherGroup> for PollenSource {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WeatherInput<'_>, _clock: Clock) -> Presence {
        presence_once_located(
            input,
            NodeValue::from(input.pollen).presence(|_| Presence::Unlisted),
        )
    }

    fn icon<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        POLLEN_FALLBACK_GLYPH.view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.pollen).view(config, |_| Space::new().into()),
        )
    }
}
