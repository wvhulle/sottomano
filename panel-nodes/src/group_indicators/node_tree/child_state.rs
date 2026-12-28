use corredo::popovers::RowToggles;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey, indicator_group_key::NodeName,
};
use sottomano_toml_config::Config;

use super::{
    GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, RestoredStates,
    ToastingState,
};
use crate::group_indicators::indicator_alert::NodeAlert;

impl Default for ChildState {
    fn default() -> Self {
        ChildState::Quiet(IndicatorState::default())
    }
}

pub enum ChildState {
    Quiet(IndicatorState),
    Toasting(ToastingState),
}

impl ChildState {
    #[must_use]
    pub const fn indicator(&self) -> &IndicatorState {
        match self {
            ChildState::Quiet(indicator) => indicator,
            ChildState::Toasting(toasting) => &toasting.indicator,
        }
    }

    pub const fn indicator_mut(&mut self) -> &mut IndicatorState {
        match self {
            ChildState::Quiet(indicator) => indicator,
            ChildState::Toasting(toasting) => &mut toasting.indicator,
        }
    }

    pub fn restore(&mut self, indicator_key: &IndicatorKey, restored: &RestoredStates) {
        match self {
            ChildState::Quiet(indicator) => restored.prepare(indicator_key, indicator),
            ChildState::Toasting(toasting) => restored.prepare_toasting(indicator_key, toasting),
        }
    }

    #[must_use]
    pub fn liveness(&self, indicator_key: &IndicatorKey, group_state: &GroupState) -> Liveness {
        match self {
            ChildState::Quiet(indicator) => indicator.liveness(indicator_key, group_state),
            ChildState::Toasting(toasting) => toasting.liveness(indicator_key, group_state),
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        indicator_key: &IndicatorKey,
        config: &Config,
        group_state: &GroupState,
    ) -> RowToggles<'node, Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.toggles(indicator_key, config),
            ChildState::Toasting(toasting) => toasting.toggles(indicator_key, config, group_state),
        }
    }

    pub fn update<Message: Send + 'static>(
        &mut self,
        indicator_key: &IndicatorKey,
        message: NodeStateMessage,
        group_state: &GroupState,
    ) -> NodeAction<Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.update(indicator_key, message, group_state),
            ChildState::Toasting(toasting) => toasting.update(indicator_key, message, group_state),
        }
    }

    pub fn raised<Message: From<NodeStateMessage> + Clone + Send + 'static>(
        &mut self,
        alert: NodeAlert<Message>,
        title: String,
        config: &Config,
        clock: Clock,
        group_state: &GroupState,
    ) -> NodeAction<Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.observed(alert.severity(), config, clock),
            ChildState::Toasting(toasting) => {
                let title = NodeName::Named(title.into());
                toasting.raised(alert, &title, config, clock, group_state)
            }
        }
    }
}
