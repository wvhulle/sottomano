use std::borrow::Cow;

use corredo::popovers::RowToggles;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::NodeName, menu_handles::menu_pins::GroupMenuPin,
    node_paths::IndicatorPath, shell_theme::alert_recovery::RecoveryHighlight,
};
use sottomano_toml_config::Config;

use super::{
    GroupState, IndicatorState, Liveness, NodeAction, NodeStateChange, NodeStateMessage,
    RaisedAlert, WatchSetting,
    menu_focus::KeptOnPanel,
    node_state::{BellSlot, toggle_slots},
};
use crate::{
    group_indicators::indicator_alert::NodeAlert,
    group_menus::group_menu_state::sqlite_node_states::{NodeStateSave, persisted},
    menu_update::ShellRequest,
};

#[derive(Debug, Clone)]
pub struct ToastingState {
    pub indicator: IndicatorState,
    pub watch: WatchSetting,
    pub default_watch: AlertWatch,
}

impl ToastingState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        indicator_path: &IndicatorPath,
        message: NodeStateMessage,
        group: &GroupState,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Change(NodeStateChange::SetWatch(watch)) => {
                self.watch = WatchSetting::Set(watch);
                NodeAction::Batch(vec![
                    self.watch_persisted(indicator_path),
                    self.watch_changed(indicator_path, group),
                ])
            }
            NodeStateMessage::GroupWatchSet => match self.watch {
                WatchSetting::Set(_) => {
                    self.watch = WatchSetting::Unset;
                    NodeAction::Batch(vec![
                        self.watch_persisted(indicator_path),
                        self.watch_changed(indicator_path, group),
                    ])
                }
                WatchSetting::Unset => self.watch_changed(indicator_path, group),
            },
            message => self.indicator.update(indicator_path, message),
        }
    }

    fn watch_persisted<Message: Send + 'static>(
        &self,
        indicator_path: &IndicatorPath,
    ) -> NodeAction<Message> {
        persisted(NodeStateSave::Watch {
            node: GroupMenuPin::Item(indicator_path.clone()),
            setting: self.watch,
        })
        .into()
    }

    pub(super) fn watch_changed<Message>(
        &self,
        indicator_path: &IndicatorPath,
        group: &GroupState,
    ) -> NodeAction<Message> {
        NodeAction::Shell(ShellRequest::AlertWatchChanged {
            indicator: indicator_path.clone(),
            watch: self.effective_watch(group),
        })
    }

    #[must_use]
    pub fn effective_watch(&self, group: &GroupState) -> AlertWatch {
        match (self.watch, group.watch) {
            (WatchSetting::Set(watch), _) | (WatchSetting::Unset, WatchSetting::Set(watch)) => {
                watch
            }
            (WatchSetting::Unset, WatchSetting::Unset) => self.default_watch,
        }
    }

    #[must_use]
    pub fn liveness(&self, group: &GroupState) -> Liveness {
        match self.effective_watch(group) {
            AlertWatch::Watched => self.indicator.presence(group).liveness(KeptOnPanel::Kept),
            AlertWatch::Unwatched => self.indicator.liveness(group),
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        indicator_path: &IndicatorPath,
        config: &Config,
        group: &GroupState,
    ) -> RowToggles<'node, Message> {
        toggle_slots(
            config,
            BellSlot::Shown(self.effective_watch(group)),
            self.indicator.pinning,
            self.indicator.pin,
            GroupMenuPin::Item(indicator_path.clone()),
        )
    }

    pub fn raised<Message: From<NodeStateMessage> + Clone + Send + 'static>(
        &mut self,
        alert: NodeAlert<Message>,
        name: &NodeName,
        config: &Config,
        clock: Clock,
        group: &GroupState,
    ) -> NodeAction<Message> {
        let recovery_expiry = match alert.recovery_highlight {
            RecoveryHighlight::Unhighlighted => NodeAction::None,
            RecoveryHighlight::Highlighted => {
                self.indicator.observed(alert.severity(), config, clock)
            }
        };
        let raised = RaisedAlert {
            name: Cow::from(name),
            panel_pin: self.indicator.toast_panel_pin(),
            watch: self.effective_watch(group),
            alert,
        };
        NodeAction::Batch(vec![NodeAction::Raised(raised), recovery_expiry])
    }
}
