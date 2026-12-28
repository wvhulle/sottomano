use corredo::popovers::RowToggles;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_key::NodeName,
    indicator_keys::child_identity::ChildIdentity, node_paths::IndicatorPath,
};
use sottomano_toml_config::Config;

use super::{GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage, ToastingState};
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

    pub fn restore(&mut self, child_key: &dyn ChildIdentity, group_state: &GroupState) {
        let stored_name = child_key.to_string();
        self.indicator_mut().pin = group_state.restored.pin(&stored_name);
        if let ChildState::Toasting(toasting) = self {
            toasting.watch = group_state.restored.watch(&stored_name);
        }
    }

    pub fn announced_watch<Message>(
        &self,
        indicator_path: &IndicatorPath,
        group_state: &GroupState,
    ) -> NodeAction<Message> {
        match self {
            ChildState::Quiet(_) => NodeAction::None,
            ChildState::Toasting(toasting) => toasting.watch_changed(indicator_path, group_state),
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
        indicator_path: &IndicatorPath,
        config: &Config,
        group_state: &GroupState,
    ) -> RowToggles<'node, Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.toggles(indicator_path, config),
            ChildState::Toasting(toasting) => toasting.toggles(indicator_path, config, group_state),
        }
    }

    pub fn update<Message: Send + 'static>(
        &mut self,
        indicator_path: &IndicatorPath,
        message: NodeStateMessage,
        group_state: &GroupState,
    ) -> NodeAction<Message> {
        match self {
            ChildState::Quiet(indicator) => indicator.update(indicator_path, message),
            ChildState::Toasting(toasting) => toasting.update(indicator_path, message, group_state),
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
