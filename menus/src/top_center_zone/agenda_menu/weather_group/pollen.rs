use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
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
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    weather::open_meteo_pollen::{Allergen, AllergenConcentration, Pollen},
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};
use uom::si::{f64::Ratio, ratio::ratio};

use crate::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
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

pub(super) fn allergen_alert(concentration: &AllergenConcentration) -> NodeAlert<NodeStateMessage> {
    NodeAlert::crossing(
        Crossing::AtOrAbove,
        &concentration.grains_per_cubic_metre,
        &allergen_limits(concentration),
        |grains| format!("{grains:.0} grains/m³"),
    )
}

fn allergen_severity(concentration: &AllergenConcentration) -> Severity {
    Crossing::AtOrAbove.severity(
        &concentration.grains_per_cubic_metre,
        &allergen_limits(concentration),
    )
}

pub struct AllergenLevel {
    pub allergen: Allergen,
    pub state: IndicatorState,
}

impl AllergenLevel {
    pub fn concentration<'pollen>(
        &self,
        pollen: &'pollen SubscribedSnapshot<Pollen>,
    ) -> Option<&'pollen AllergenConcentration> {
        pollen
            .get()?
            .airborne()
            .find(|concentration| concentration.allergen == self.allergen)
    }

    pub fn presence(&self, pollen: &SubscribedSnapshot<Pollen>) -> Presence {
        match self.concentration(pollen) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn look(&self, pollen: &SubscribedSnapshot<Pollen>) -> StatusLook {
        StatusLook {
            severity: match self.concentration(pollen) {
                Some(concentration) => allergen_severity(concentration),
                None => Severity::Normal,
            },
            ..StatusLook::default()
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        pollen: &SubscribedSnapshot<Pollen>,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            allergen_glyph(self.allergen),
            self.look(pollen),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        pollen: &'node SubscribedSnapshot<Pollen>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(pollen).view(config, |_| match self.concentration(pollen) {
            Some(concentration) => Gauge::new(
                allergen_gauge_fill(concentration),
                self.look(pollen),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into(),
            None => Space::new().into(),
        })
    }
}

impl PanelNode for AllergenLevel {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<Pollen>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<Pollen>>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.reading))
                    .value(self.value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.reading))
                .value(self.value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.reading),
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

impl HoverCarded for AllergenLevel {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<Pollen>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.allergen.name())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let pollen = input.reading;
        let sections = 'sections: {
            let Some(concentration) = self.concentration(pollen) else {
                break 'sections Vec::new();
            };
            pollen.hover_card_with(allergen_hover_card(concentration))
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}

pub struct PollenSource {
    pub state: IndicatorState,
}

impl PollenSource {}

impl PanelNode for PollenSource {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<Pollen>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<Pollen>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            pollen: &'node SubscribedSnapshot<Pollen>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(pollen).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            POLLEN_FALLBACK_GLYPH.view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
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

impl HoverCarded for PollenSource {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<Pollen>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Pollen::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let pollen = input.reading;
        let sections = { pollen.sections_described_by(|_| Vec::new()) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
