use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    weather::open_meteo_wind::{Wind, WindSource},
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::agenda_menu::weather_group::{
    WeatherGroup, WeatherIndicatorMessage, WeatherInput, presence_once_located,
};

#[must_use]
pub fn wind_section(wind: &Wind) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Speed", Quantity::wind_speed(wind.speed)),
        LabeledValue::new("Beaufort", Quantity::count(wind.beaufort())),
        LabeledValue::new("Gusts", Quantity::wind_speed(wind.gusts)),
        LabeledValue::new("From", wind.compass_point()),
        LabeledValue::new("Bearing", Quantity::angle(wind.direction)),
    ]))
}

fn wind_severity(wind: &Wind) -> Severity {
    match wind.beaufort() {
        0..=6 => Severity::Normal,
        7..=8 => Severity::Warning,
        _ => Severity::Critical,
    }
}

pub struct WindForce {
    pub state: ChildState,
    pub wind: LatestSourceValue<WindSource>,
    pub sections: BTreeMap<WindForceSection, SectionNode<WindForce>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindForceSection {
    Wind,
}

impl Default for WindForce {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            wind: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                WindForceSection::Wind,
                SectionNode::<WindForce>::listed(
                    WindSource::NAME,
                    |node, _input, _config, _clock| node.wind.section(wind_section),
                ),
            )]),
        }
    }
}

impl Display for WindForce {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(WindSource::NAME)
    }
}

impl Index<WindForceSection> for WindForce {
    type Output = SectionNode<WindForce>;

    fn index(&self, section: WindForceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WindForce {
    type ChildKey = WindForceSection;
    type Child = SectionNode<WindForce>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = WindForceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WeatherGroup> for WindForce {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WeatherInput<'_>, _clock: Clock) -> Presence {
        presence_once_located(input, Presence::Listed)
    }

    fn node_glyph(&self) -> IconGlyph {
        WeatherIcon::StrongWind.into()
    }

    fn icon<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        let look = StatusLook {
            severity: match self.wind.get() {
                Some(wind) => wind_severity(wind),
                None => Severity::Normal,
            },
            ..StatusLook::default()
        };
        status_glyph(
            self.node_glyph(),
            self.state.indicator().recovery.shown_look(look, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.wind).view(config, |wind| {
            panel_figures(
                &config.theme.font,
                format!("{} Bft {}", wind.beaufort(), wind.compass_point()),
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: WeatherIndicatorMessage,
        _input: WeatherInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<WeatherIndicatorMessage>> {
        let WeatherIndicatorMessage::Wind(delivery) = message else {
            return NodeAction::None;
        };
        self.wind.receive(delivery, clock);
        match self.wind.get() {
            Some(wind) => self
                .state
                .indicator_mut()
                .observed(wind_severity(wind), config, clock),
            None => NodeAction::None,
        }
    }
}
