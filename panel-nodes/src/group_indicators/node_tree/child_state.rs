use corredo::popovers::RowToggles;
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_key::NodeName};
use sottomano_toml_config::Config;

use super::{GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, ToastingState};
use crate::group_indicators::indicator_alert::NodeAlert;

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

    #[must_use]
    pub fn liveness(&self, group_state: &GroupState) -> Liveness {
        match self {
            ChildState::Quiet(indicator) => indicator.liveness(group_state),
            ChildState::Toasting(toasting) => toasting.liveness(group_state),
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        config: &Config,
        group_state: &GroupState,
    ) -> RowToggles<'node, Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.toggles(config),
            ChildState::Toasting(toasting) => toasting.toggles(config, group_state),
        }
    }

    pub fn update<Message: Send + 'static>(
        &mut self,
        message: NodeStateMessage,
        group_state: &GroupState,
    ) -> NodeAction<Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.update(message, group_state),
            ChildState::Toasting(toasting) => toasting.update(message, group_state),
        }
    }

    pub fn raised<Message: From<NodeStateMessage> + Clone + Send + 'static>(
        &mut self,
        alert: &NodeAlert<Message>,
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
