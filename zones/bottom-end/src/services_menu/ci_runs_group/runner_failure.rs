use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::ci_task::{CiRunnerKind, WatchedCiRunner};

const FAILED_RUNNER_LOOK: StatusLook = StatusLook {
    severity: Severity::Critical,
    activity: Activity::Off,
};

#[derive(Clone, Copy)]
pub struct CiRunnerFromParent<'parent> {
    pub watched: WatchedCiRunner<'parent>,
}

pub struct CiRunnerFailureRow {
    pub kind: CiRunnerKind,
    pub runner_label: String,
    pub state: IndicatorState,
}

impl CiRunnerFailureRow {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        status_glyph(
            self.kind.runner_icon(),
            FAILED_RUNNER_LOOK,
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for CiRunnerFailureRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = CiRunnerFromParent<'parent>;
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
            watched: WatchedCiRunner<'node>,
        ) -> Element<'node, NodeStateMessage> {
            panel_text(&config.theme.font, watched.status_text())
                .style(FAILED_RUNNER_LOOK.text_style())
                .into()
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(value_view(config, from_parent.watched))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(value_view(config, from_parent.watched))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.watched),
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

impl CardedNode for CiRunnerFailureRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.runner_label.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let watched = from_parent.watched;
        let sections: Vec<Section> = { watched.failure_section().into_iter().collect() };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
