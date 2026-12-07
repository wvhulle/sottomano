use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{SnapshotFetch, SnapshotSource, weather::open_meteo_wind::Wind};
use sottomano_toml_config::{Config, severity::Severity};

use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

#[must_use]
pub fn wind_hover_card(wind: &Wind) -> Vec<Section> {
    vec![Section::new(
        "Now",
        dictionary_table([
            LabeledValue::new("Speed", Quantity::wind_speed(wind.speed)),
            LabeledValue::new("Beaufort", Quantity::count(wind.beaufort())),
            LabeledValue::new("Gusts", Quantity::wind_speed(wind.gusts)),
            LabeledValue::new("From", wind.compass_point()),
            LabeledValue::new("Bearing", Quantity::angle(wind.direction)),
        ]),
    )]
}

fn wind_severity(wind: &Wind) -> Severity {
    match wind.beaufort() {
        0..=6 => Severity::Normal,
        7..=8 => Severity::Warning,
        _ => Severity::Critical,
    }
}

pub struct WindForce {
    pub wind: SubscribedSnapshot<Wind>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum WindForceMessage {
    Wind(SnapshotFetch<Wind>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WindForceMessage {
    fn from(message: NodeStateMessage) -> Self {
        WindForceMessage::State(message)
    }
}

impl WindForce {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, WindForceMessage> {
        let look = StatusLook {
            severity: match self.wind.get() {
                Some(wind) => wind_severity(wind),
                None => Severity::Normal,
            },
            ..StatusLook::default()
        };
        status_glyph(
            IconGlyph::from(WeatherIcon::StrongWind),
            look,
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, WindForceMessage> {
        NodeValue::from(&self.wind).view(config, |wind| {
            panel_text(
                &config.theme.font,
                format!("{} Bft {}", wind.beaufort(), wind.compass_point()),
            )
            .into()
        })
    }
}

impl PanelNode for WindForce {
    type Message = WindForceMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, WindForceMessage> {
        match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: WindForceMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WindForceMessage> {
        match message {
            WindForceMessage::Wind(delivery) => {
                self.wind.receive(delivery, clock);
                match self.wind.get() {
                    Some(wind) => self.state.raised(
                        NodeAlert::from(wind_severity(wind)),
                        &self.name(),
                        config,
                        clock,
                    ),
                    None => NodeAction::None,
                }
            }
            WindForceMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for WindForce {
    type CardInput<'input> = NodePlace;

    fn name(&self) -> NodeName {
        NodeName::fixed(Wind::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = { self.wind.sections_described_by(wind_hover_card) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
