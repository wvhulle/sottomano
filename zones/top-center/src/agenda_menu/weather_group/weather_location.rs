use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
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

pub struct WeatherLocation {
    pub state: ChildState,
    pub sections: BTreeMap<WeatherLocationSection, SectionNode<WeatherLocation>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WeatherLocationSection {
    Position,
}

impl Default for WeatherLocation {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                WeatherLocationSection::Position,
                SectionNode::<WeatherLocation>::listed(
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
        }
    }
}

impl Display for WeatherLocation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(LocationUpdateSource::NAME)
    }
}

impl Index<WeatherLocationSection> for WeatherLocation {
    type Output = SectionNode<WeatherLocation>;

    fn index(&self, section: WeatherLocationSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WeatherLocation {
    type ChildKey = WeatherLocationSection;
    type Child = SectionNode<WeatherLocation>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = WeatherLocationSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WeatherGroup> for WeatherLocation {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WeatherInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.location).presence(|_| Presence::Unlisted)
    }

    fn icon<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        IconGlyph::from(Phosphor::CloudSun(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.location).view(config, |_| Space::new().into()),
        )
    }
}
