use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    DecodeRate, LlamaServer, LlamaServerSource,
};
use sottomano_toml_config::Config;
use uom::si::frequency::hertz;

pub struct GenerationRateRow {
    pub title: String,
    pub state: IndicatorState,
}

impl PanelNode for GenerationRateRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<LlamaServerSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            server: &'node LlamaServer,
        ) -> Element<'node, NodeStateMessage> {
            match server.generation_rate {
                DecodeRate::Measured(rate) => panel_figures(
                    &config.theme.font,
                    format!("{:.0} tok/s", rate.token_frequency.get::<hertz>()),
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

        let Some(server) = from_parent.get() else {
            return Space::new().into();
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, server))
                    .value(value_view(config, server))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, server))
                .value(value_view(config, server))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, server),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for GenerationRateRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let Some(server) = from_parent.get() else {
            return self.gestures(config, from_parent).hover_card(Vec::new());
        };
        let sections = {
            match server.generation_rate {
                DecodeRate::Measured(rate) => {
                    vec![from_parent.titled_section("Throughput", |_| {
                        SectionBody::from(dictionary_table([LabeledValue::new(
                            "Decoding",
                            Quantity::token_rate(rate),
                        )]))
                    })]
                }
                DecodeRate::Unmeasured => Vec::new(),
            }
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
