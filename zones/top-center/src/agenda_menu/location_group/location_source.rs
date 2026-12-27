use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    IndexedIndicator, IndicatorNode, IndicatorState, NodeValue, Presence, PressStates, SectionNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};
use sottomano_toml_config::Config;

use super::{LOCATION_GLYPH, LocationGroup};

pub struct LocationSource;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LocationSourceSection {
    Fix,
}

pub fn location_source_indicator()
-> IndexedIndicator<LocationSource, LocationSourceSection, (), LocationGroup> {
    IndexedIndicator {
        node: LocationSource,
        sections: BTreeMap::from([(
            LocationSourceSection::Fix,
            SectionNode::<LocationSource, LocationGroup>::listed(
                LocationUpdateSource::NAME,
                |_node, input, _config, _clock| {
                    input.section(|fix| {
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

impl Display for LocationSource {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(LocationUpdateSource::NAME)
    }
}

impl IndicatorNode<LocationGroup> for LocationSource {
    fn presence(&self, input: &LatestSourceValue<LocationUpdateSource>) -> Presence {
        NodeValue::from(input).presence(|_| Presence::Unlisted)
    }

    fn icon<'node>(
        &'node self,
        _input: &'node LatestSourceValue<LocationUpdateSource>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        LOCATION_GLYPH.view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: &'node LatestSourceValue<LocationUpdateSource>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(NodeValue::from(input).view(config, |_| Space::new().into()))
    }
}
