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
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{DecodeRate, LlamaServer};
use sottomano_toml_config::Config;
use uom::si::frequency::hertz;

pub struct GenerationRateRow {
    pub title: String,
    pub state: IndicatorState,
}

impl GenerationRateRow {}

impl PanelNode for GenerationRateRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LlamaServer;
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

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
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
        let server = from_parent;
        let sections = {
            match server.generation_rate {
                DecodeRate::Measured(rate) => vec![Section {
                    title: "Throughput",
                    badge: SectionBadge::ShellBuilt,
                    body: SectionBody::from(dictionary_table([LabeledValue::new(
                        "Decoding",
                        Quantity::measured(rate.get::<hertz>(), DisplayUnit::TokensPerSecond, 0),
                    )])),
                }],
                DecodeRate::Unmeasured => Vec::new(),
            }
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
