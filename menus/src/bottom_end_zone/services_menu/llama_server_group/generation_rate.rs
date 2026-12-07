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

use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
    PanelNode, PlacedReading,
};

pub struct GenerationRateRow {
    pub title: String,
    pub state: IndicatorState,
}

impl GenerationRateRow {}

impl PanelNode for GenerationRateRow {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, LlamaServer>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, LlamaServer>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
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

        fn icon_view<'node>(
            config: &Config,
            _server: &LlamaServer,
        ) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Lightning(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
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

impl HoverCarded for GenerationRateRow {
    type CardInput<'input> = PlacedReading<'input, LlamaServer>;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let server = input.reading;
        let sections = {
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
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
