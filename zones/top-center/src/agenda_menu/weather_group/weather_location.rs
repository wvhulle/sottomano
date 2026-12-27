use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    IndexedIndicator, IndicatorNode, IndicatorState, NodeValue, Presence, PressStates, SectionNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};
use sottomano_toml_config::Config;

use crate::agenda_menu::weather_group::{WeatherGroup, WeatherIndicatorMessage, WeatherInput};

pub struct WeatherLocation;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WeatherLocationSection {
    Position,
}

pub fn weather_location_indicator()
-> IndexedIndicator<WeatherLocation, WeatherLocationSection, (), WeatherGroup> {
    IndexedIndicator {
        node: WeatherLocation,
        sections: BTreeMap::from([(
            WeatherLocationSection::Position,
            SectionNode::<WeatherLocation, WeatherGroup>::listed(
                LocationUpdateSource::NAME,
                |_node, input, _config, _clock| {
                    input.location.section(|fix| {
                        SectionBody::from(dictionary_table([
                            LabeledValue::new(
                                "Latitude",
                                Quantity::angle(fix.fix.position.latitude).decimals(4),
                            ),
                            LabeledValue::new(
                                "Longitude",
                                Quantity::angle(fix.fix.position.longitude).decimals(4),
                            ),
                        ]))
                    })
                },
            ),
        )]),
        press_states: PressStates::default(),
    }
}

impl Display for WeatherLocation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(LocationUpdateSource::NAME)
    }
}

impl IndicatorNode<WeatherGroup> for WeatherLocation {
    fn presence(&self, input: WeatherInput<'_>) -> Presence {
        NodeValue::from(input.location).presence(|_| Presence::Unlisted)
    }

    fn icon<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        IconGlyph::from(Phosphor::CloudSun(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WeatherInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.location).view(config, |_| Space::new().into()),
        )
    }
}
