use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use situo_client::LocationUpdate;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use crate::group_indicators::{
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct WeatherLocation {
    pub state: IndicatorState,
}

impl WeatherLocation {}

impl PanelNode for WeatherLocation {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<LocationUpdate>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<LocationUpdate>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            location: &'node SubscribedSnapshot<LocationUpdate>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(location).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::CloudSun(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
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

impl HoverCarded for WeatherLocation {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<LocationUpdate>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(LocationUpdate::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let location = input.reading;
        let sections = { location.sections_described_by(|_| Vec::new()) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
