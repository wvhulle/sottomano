use std::borrow::Cow;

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
use sottomano_toml_config::Config;
use uom::si::{f64::Frequency, frequency::hertz};

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct GenerationRate<'view> {
    pub rate: Frequency,
    pub server: &'view str,
}

impl GenerationRate<'_> {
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

impl<'model> PanelNode<'model> for GenerationRate<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(format!("{} generation rate", self.server)))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Lightning(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for GenerationRate<'model> {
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
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{:.0} tok/s", self.rate.get::<hertz>())),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
