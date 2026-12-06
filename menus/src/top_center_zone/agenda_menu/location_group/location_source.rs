use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName, shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{SnapshotSource, weather::situo_location_fix::Location};
use sottomano_toml_config::Config;

use super::{LOCATION_GLYPH, LocationRowInput};
use crate::group_indicators::{
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct LocationSource {
    pub state: IndicatorState,
}

impl LocationSource {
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
        LOCATION_GLYPH.view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        location: &'node SubscribedSnapshot<Location>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(location).view(config, |_| Space::new().into())
    }
}

impl PanelNode for LocationSource {
    type Message = NodeStateMessage;
    type Input<'input> = LocationRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LocationRowInput<'node>,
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
