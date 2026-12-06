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
    hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{SnapshotSource, weather::situo_location_fix::Location};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Clone, Copy)]
pub struct WeatherLocationInput<'input> {
    pub location: &'input SubscribedSnapshot<Location>,
    pub place: NodePlace,
}

pub struct WeatherLocation {
    pub state: IndicatorState,
}

impl WeatherLocation {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(Location::NAME)
    }

    pub fn presence(&self, location: &SubscribedSnapshot<Location>) -> Presence {
        match NodeValue::from(location) {
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    pub fn sections(&self, location: &SubscribedSnapshot<Location>) -> Vec<Section> {
        location.sections_described_by(|_| Vec::new())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::CloudSun(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        location: &'node SubscribedSnapshot<Location>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(location).view(config, |_| Space::new().into())
    }
}

impl PanelNode for WeatherLocation {
    type Message = NodeStateMessage;
    type Input<'input> = WeatherLocationInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: WeatherLocationInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.location))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.location))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.location),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
