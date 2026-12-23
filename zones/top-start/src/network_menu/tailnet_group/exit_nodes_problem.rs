use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, MissingCause, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_exit_nodes::{TailscaleExitNodes, TailscaleExitNodesSource},
};
use sottomano_toml_config::Config;

pub struct ExitNodesProblem {
    pub state: IndicatorState,
}

impl PanelNode for ExitNodesProblem {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<TailscaleExitNodesSource>;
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
            exit_nodes: &'node LatestSourceValue<TailscaleExitNodesSource>,
        ) -> Element<'node, NodeStateMessage> {
            match exit_nodes.failure() {
                Some(_read_failure) => NodeValue::<()>::Missing(MissingCause::Failed)
                    .view(config, |()| Space::new().into()),
                None => Space::new().into(),
            }
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::SignOut(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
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

impl CardedNode for ExitNodesProblem {
    fn name(&self) -> NodeName {
        NodeName::fixed(TailscaleExitNodesSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let exit_nodes = from_parent;
        self.gestures(config, from_parent)
            .hover_card([exit_nodes.section(|exit_nodes| match exit_nodes {
                TailscaleExitNodes::Running(exit_node_choices) => {
                    SectionBody::from(dictionary_table([LabeledValue::new(
                        "Exit nodes offered",
                        Quantity::count(exit_node_choices.options.len()),
                    )]))
                }
                TailscaleExitNodes::NotRunning => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("Tailscale is not running".into()),
                },
            })])
    }
}
