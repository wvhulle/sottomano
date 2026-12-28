use std::sync::Arc;

use corredo::{
    popovers::{NestedMenuOpenTrigger, RowToggles},
    transitions::ExpansionState,
};
use iced::Element;
use sottomano_surfaces::{
    hover_cards::{HoverTarget, hover_card_body::shown_hover_card::AlertWatch, hoverable},
    menu_handles::menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
    node_paths::group_paths::GroupPath,
};
use sottomano_toml_config::Config;

use super::{
    GroupFocus, Liveness, MenuPresence, NodeAction, NodeOpening, NodeStateChange, NodeStateMessage,
    PinState, ToastingState, WatchSetting,
    menu_focus::KeptOnPanel,
    node_state::{BellSlot, toggle_slots},
};
use crate::{
    group_indicators::indicator_controls::IndicatorPinning,
    group_menus::group_menu_state::sqlite_node_states::{
        NodeStateSave, StoredNodeStates, persisted,
    },
    menu_update::ShellRequest,
};

#[derive(Debug, Clone)]
pub struct GroupState {
    pub pin: PinState,
    pub watch: WatchSetting,
    pub focus: GroupFocus,
    pub panel_expansion: ExpansionState,
    pub restored: Arc<StoredNodeStates>,
}

impl Default for GroupState {
    fn default() -> Self {
        Self {
            pin: PinState::Unpinned,
            watch: WatchSetting::Unset,
            focus: GroupFocus::default(),
            panel_expansion: ExpansionState::Collapsed,
            restored: Arc::default(),
        }
    }
}

impl GroupState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        group_path: &GroupPath,
        message: NodeStateMessage,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Hovered(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            NodeStateMessage::Inspected(indicator_path) => {
                NodeAction::Shell(ShellRequest::InspectRow(indicator_path))
            }
            NodeStateMessage::Change(NodeStateChange::TogglePin) => {
                self.pin = self.pin.toggled();
                persisted(NodeStateSave::Pin {
                    node: GroupMenuPin::Group(group_path.clone()),
                    pin: self.pin,
                })
                .into()
            }
            NodeStateMessage::Change(NodeStateChange::TogglePanelExpansion) => {
                self.panel_expansion = match self.panel_expansion {
                    ExpansionState::Expanded => ExpansionState::Collapsed,
                    ExpansionState::Collapsed => ExpansionState::Expanded,
                };
                NodeAction::None
            }
            NodeStateMessage::CollapsePanelGroups => {
                self.panel_expansion = ExpansionState::Collapsed;
                NodeAction::None
            }
            NodeStateMessage::Change(NodeStateChange::SetWatch(watch)) => {
                self.watch = WatchSetting::Set(watch);
                persisted(NodeStateSave::Watch {
                    node: GroupMenuPin::Group(group_path.clone()),
                    setting: self.watch,
                })
                .into()
            }
            NodeStateMessage::Restore(stored) => {
                let whole_group = GroupMenuPin::Group(group_path.clone());
                self.pin = stored.pin(&whole_group);
                self.watch = stored.watch(&whole_group);
                self.restored = stored;
                NodeAction::None
            }
            NodeStateMessage::Focus(focus) => {
                self.focus = focus.on_group(group_path);
                NodeAction::None
            }
            NodeStateMessage::Addressed(..)
            | NodeStateMessage::BusConnectionChanged(_)
            | NodeStateMessage::RecoveryHighlightElapsed
            | NodeStateMessage::GroupWatchSet => NodeAction::None,
        }
    }

    #[must_use]
    pub fn presence(&self) -> MenuPresence {
        self.focus.group
    }

    #[must_use]
    pub fn opening(&self) -> NodeOpening {
        self.presence().opening()
    }

    #[must_use]
    pub fn liveness(&self) -> Liveness {
        let kept_on_panel = match self.pin {
            PinState::Pinned => KeptOnPanel::Kept,
            PinState::Unpinned => KeptOnPanel::Dropped,
        };
        self.presence().liveness(kept_on_panel)
    }

    #[must_use]
    pub fn panel_item<'node, Message: From<NodeStateMessage> + 'static>(
        &self,
        group_path: &GroupPath,
        element: Element<'node, Message>,
    ) -> Element<'node, Message> {
        hoverable(
            NestedMenuOpenTrigger::Hover,
            element,
            HoverTarget::PinnedOnPanel(Box::new(PanelPin {
                menu: group_path.into(),
                entry: GroupMenuPin::Group(group_path.clone()),
                duration: PanelPinDuration::Permanent,
            })),
            |hover| Message::from(NodeStateMessage::Hovered(hover)),
        )
    }

    #[must_use]
    pub fn toggles<'node, 'rows, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        group_path: &GroupPath,
        config: &Config,
        toasting_rows: impl IntoIterator<Item = &'rows ToastingState>,
    ) -> RowToggles<'node, Message> {
        let watch = match self.watch {
            WatchSetting::Set(watch) => watch,
            WatchSetting::Unset => AlertWatch::Unwatched,
        };
        let bell_slot = match toasting_rows.into_iter().next() {
            Some(_) => BellSlot::Shown(watch),
            None => BellSlot::Absent,
        };
        toggle_slots(
            config,
            bell_slot,
            IndicatorPinning::Pinnable,
            self.pin,
            GroupMenuPin::Group(group_path.clone()),
        )
    }
}
