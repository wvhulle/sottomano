use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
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
        pollen: &'pollen LatestSourceValue<PollenForecastSource>,
    ) -> Option<&'pollen AllergenConcentration> {
        pollen
            .get()?
            .airborne()
            .find(|concentration| concentration.allergen == self.allergen)
    }

    pub fn presence(&self, pollen: &LatestSourceValue<PollenForecastSource>) -> Presence {
        match self.concentration(pollen) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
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

    fn icon_view<'node>(
        &self,
        config: &Config,
        pollen: &LatestSourceValue<PollenForecastSource>,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            allergen_glyph(self.allergen),
            self.state.recovery.shown_look(self.look(pollen), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        pollen: &'node LatestSourceValue<PollenForecastSource>,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(pollen).view(config, move |_| match self.concentration(pollen) {
            Some(concentration) => Gauge::new(
                allergen_gauge_fill(concentration),
                self.state.recovery.shown_look(self.look(pollen), clock),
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
    type FromParent<'parent> = &'parent LatestSourceValue<PollenForecastSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent, clock))
                    .value(self.value_view(config, from_parent, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent, clock))
                .value(self.value_view(config, from_parent, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent, clock),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for AllergenLevel {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.allergen.name())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let pollen = from_parent;
        let sections = [pollen.section(|_| match self.concentration(pollen) {
            Some(concentration) => allergen_section(concentration),
            None => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("not in the air today".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}

pub struct PollenSource {
    pub state: IndicatorState,
}

impl PanelNode for PollenSource {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<PollenForecastSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            pollen: &'node LatestSourceValue<PollenForecastSource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(pollen).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            POLLEN_FALLBACK_GLYPH.view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for PollenSource {
    fn name(&self) -> NodeName {
        NodeName::fixed(PollenForecastSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let pollen = from_parent;
        self.gestures(config, from_parent)
            .hover_card([pollen.section(|pollen_reading| {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Allergens in the air",
                    Quantity::count(pollen_reading.airborne().count()),
                )]))
            })])
    }
}
