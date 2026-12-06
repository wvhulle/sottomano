use std::borrow::Cow;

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
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{DecodeRate, LlamaServer};
use sottomano_toml_config::Config;
use uom::si::frequency::hertz;

use super::LlamaServerInput;
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
};

pub struct GenerationRateRow {
    pub title: String,
    pub state: IndicatorState,
}

impl GenerationRateRow {
    pub fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    pub fn sections(&self, server: &LlamaServer) -> Vec<Section> {
        match server.generation_rate {
            DecodeRate::Measured(rate) => vec![Section::new(
                "Throughput",
                dictionary_table([LabeledValue::new(
                    "Decoding",
                    Quantity::measured(rate.get::<hertz>(), DisplayUnit::TokensPerSecond, 0),
                )]),
            )],
            DecodeRate::Unmeasured => Vec::new(),
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        _server: &LlamaServer,
    ) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::Lightning(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        server: &'node LlamaServer,
    ) -> Element<'node, NodeStateMessage> {
        match server.generation_rate {
            DecodeRate::Measured(rate) => panel_text(
                &config.theme.font,
                format!("{:.0} tok/s", rate.get::<hertz>()),
            )
            .into(),
            DecodeRate::Unmeasured => Space::new().into(),
        }
    }
}

impl PanelNode for GenerationRateRow {
    type Message = NodeStateMessage;
    type Input<'input> = LlamaServerInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LlamaServerInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| self.icon_view(config, input.server))
                    .value(self.value_view(config, input.server))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.server))
                .value(self.value_view(config, input.server))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.server),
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
