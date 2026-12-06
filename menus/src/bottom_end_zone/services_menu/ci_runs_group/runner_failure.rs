use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::Section,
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
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
};

const FAILED_RUNNER_LOOK: StatusLook = StatusLook {
    severity: Severity::Critical,
    activity: Activity::Off,
};

#[derive(Clone, Copy)]
pub struct CiRunnerInput<'input> {
    pub watched: WatchedCiRunner<'input>,
    pub place: NodePlace,
}

pub struct CiRunnerFailureRow {
    pub kind: CiRunnerKind,
    pub runner_label: String,
    pub state: IndicatorState,
}

impl CiRunnerFailureRow {
    pub fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.runner_label.clone()))
    }

    pub fn sections(&self, watched: WatchedCiRunner<'_>) -> Vec<Section> {
        watched.failure_section().into_iter().collect()
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        status_glyph(
            self.kind.runner_icon(),
            FAILED_RUNNER_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        watched: WatchedCiRunner<'node>,
    ) -> Element<'node, NodeStateMessage> {
        panel_text(&config.theme.font, watched.status_text())
            .style(FAILED_RUNNER_LOOK.text_style())
            .into()
    }
}

impl PanelNode for CiRunnerFailureRow {
    type Message = NodeStateMessage;
    type Input<'input> = CiRunnerInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: CiRunnerInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.watched))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.watched))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.watched),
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
