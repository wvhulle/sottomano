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
use sottomano_system_readings::{
    SnapshotSource, network_connectivity::tailscale_exit_nodes::TailscaleExitNodes,
};
use sottomano_toml_config::Config;

use super::{TailnetReadings, TailnetRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    Presence,
};

pub struct ExitNodesProblem {
    pub state: IndicatorState,
}

impl ExitNodesProblem {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(TailscaleExitNodes::NAME)
    }

    pub fn presence(&self, readings: &TailnetReadings) -> Presence {
        match readings.exit_nodes.failure() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readings: &TailnetReadings) -> Vec<Section> {
        readings.exit_nodes.sections_described_by(|_| Vec::new())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::SignOut(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node TailnetReadings,
    ) -> Element<'node, NodeStateMessage> {
        match readings.exit_nodes.failure() {
            Some(failure) => NodeValue::from(failure).view(config, |_| Space::new().into()),
            None => Space::new().into(),
        }
    }
}

impl PanelNode for ExitNodesProblem {
    type Message = NodeStateMessage;
    type Input<'input> = TailnetRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: TailnetRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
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
