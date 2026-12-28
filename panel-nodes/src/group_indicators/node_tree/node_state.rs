use std::sync::Arc;

use corredo::{
    popovers::{
        LabelMark, MenuItem, MenuRowEmphasis, NestedMenuOpenTrigger, RowToggles, anchor_marker,
    },
    theming::{outline_color, secondary_text_color, text_color},
    transitions::ExpansionState,
};
use iced::{
    Element, Task,
    widget::{Space, mouse_area},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        glyph_button::glyph_button,
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        HoverCardMessage, HoverTarget, hover_card_body::shown_hover_card::AlertWatch, hoverable,
    },
    menu_handles::{
        menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
        node_key::NodeKey,
    },
    node_paths::{IndicatorPath, group_paths::GroupPath},
    notification_toasts::ongoing_toast::ToastPanelPin,
    shell_theme::alert_recovery::RecoveryChange,
};
use sottomano_toml_config::{Config, severity::Severity};
use tokio::time::sleep;

use super::{
    AlertRecovery, BusConnectionChange, GroupState, Liveness, MenuFocus, MenuPresence, NodeAction,
    NodeOpening, NodeTarget, RowFocus, menu_focus::KeptOnPanel,
};
use crate::{
    group_indicators::indicator_controls::IndicatorPinning,
    group_menus::group_menu_state::{
        StoredNodeStates,
        sqlite_node_states::{NodeStateSave, persisted},
    },
    menu_update::ShellRequest,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PinState {
    Pinned,
    #[default]
    Unpinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WatchSetting {
    #[default]
    Unset,
    Set(AlertWatch),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStateChange {
    TogglePin,
    SetWatch(AlertWatch),
    TogglePanelExpansion,
}

#[derive(Debug, Clone)]
pub enum NodeStateMessage {
    Change(NodeStateChange),
    Restore(Arc<StoredNodeStates>),
    GroupWatchSet,
    Focus(MenuFocus),
    CollapsePanelGroups,
    BusConnectionChanged(BusConnectionChange),
    Addressed(NodeTarget, NodeStateChange),
    Hovered(HoverCardMessage),
    Inspected(IndicatorPath),
    RecoveryHighlightElapsed,
}

impl From<NodeStateChange> for NodeStateMessage {
    fn from(change: NodeStateChange) -> Self {
        NodeStateMessage::Change(change)
    }
}

#[derive(Debug, Clone)]
pub struct IndicatorState {
    pub pin: PinState,
    pub pinning: IndicatorPinning,
    pub recovery: AlertRecovery,
    pub focus: RowFocus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BellSlot {
    Absent,
    Shown(AlertWatch),
}

impl Default for IndicatorState {
    fn default() -> Self {
        Self {
            pin: PinState::Unpinned,
            pinning: IndicatorPinning::Pinnable,
            recovery: AlertRecovery::default(),
            focus: RowFocus::default(),
        }
    }
}

impl PinState {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            PinState::Pinned => PinState::Unpinned,
            PinState::Unpinned => PinState::Pinned,
        }
    }
}

pub(super) fn toggle_slots<'node, Message: From<NodeStateMessage> + Clone + 'node>(
    config: &Config,
    bell_slot: BellSlot,
    pinning: IndicatorPinning,
    pin: PinState,
    pin_entry: GroupMenuPin,
) -> RowToggles<'node, Message> {
    let icon_size_px = config.theme.font.icon_size_px;
    let toggle_watch = |watch: AlertWatch| {
        Message::from(NodeStateMessage::Change(NodeStateChange::SetWatch(
            watch.toggled(),
        )))
    };
    let label_mark = match bell_slot {
        BellSlot::Absent => LabelMark::Absent,
        BellSlot::Shown(AlertWatch::Watched) => LabelMark::Shown(glyph_button(
            Phosphor::BellRinging(Weight::Fill),
            icon_size_px,
            secondary_text_color,
            toggle_watch(AlertWatch::Watched),
        )),
        BellSlot::Shown(AlertWatch::Unwatched) => LabelMark::Shown(glyph_button(
            Phosphor::Bell(Weight::Regular),
            icon_size_px,
            outline_color,
            toggle_watch(AlertWatch::Unwatched),
        )),
    };
    let trailing = match (pinning, pin) {
        (IndicatorPinning::Unpinnable, _) => {
            Space::new().width(icon_size_px).height(icon_size_px).into()
        }
        (IndicatorPinning::ForcedByConfig { .. }, _) => {
            IconGlyph::from(Phosphor::LockSimple(Weight::Fill)).view(icon_size_px, text_color)
        }
        (IndicatorPinning::Pinnable, PinState::Pinned) => anchor_marker(
            glyph_button(
                Phosphor::PushPin(Weight::Fill),
                icon_size_px,
                secondary_text_color,
                Message::from(NodeStateMessage::Change(NodeStateChange::TogglePin)),
            ),
            pin_entry,
        ),
        (IndicatorPinning::Pinnable, PinState::Unpinned) => anchor_marker(
            glyph_button(
                Phosphor::PushPin(Weight::Regular),
                icon_size_px,
                outline_color,
                Message::from(NodeStateMessage::Change(NodeStateChange::TogglePin)),
            ),
            pin_entry,
        ),
    };
    RowToggles {
        label_mark,
        trailing,
    }
}

impl IndicatorState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        indicator_path: &IndicatorPath,
        message: NodeStateMessage,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Hovered(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            NodeStateMessage::Inspected(inspected) => {
                NodeAction::Shell(ShellRequest::InspectRow(inspected))
            }
            NodeStateMessage::Change(NodeStateChange::TogglePin) => {
                self.pin = self.pin.toggled();
                NodeAction::Batch(vec![
                    persisted(NodeStateSave::Pin {
                        node: GroupMenuPin::Item(indicator_path.clone()),
                        pin: self.pin,
                    })
                    .into(),
                    NodeAction::Shell(ShellRequest::PanelPinChanged {
                        indicator: indicator_path.clone(),
                        panel_pin: self.toast_panel_pin(),
                    }),
                ])
            }
            NodeStateMessage::Change(
                NodeStateChange::TogglePanelExpansion | NodeStateChange::SetWatch(_),
            )
            | NodeStateMessage::Restore(_)
            | NodeStateMessage::GroupWatchSet
            | NodeStateMessage::CollapsePanelGroups
            | NodeStateMessage::BusConnectionChanged(_)
            | NodeStateMessage::Addressed(..)
            | NodeStateMessage::RecoveryHighlightElapsed
            | NodeStateMessage::Focus(_) => NodeAction::None,
        }
    }

    pub(super) fn toast_panel_pin(&self) -> ToastPanelPin {
        match self.pinning {
            IndicatorPinning::Pinnable => match self.pin {
                PinState::Pinned => ToastPanelPin::Pinned,
                PinState::Unpinned => ToastPanelPin::Unpinned,
            },
            IndicatorPinning::ForcedByConfig { .. } | IndicatorPinning::Unpinnable => {
                ToastPanelPin::Unpinnable
            }
        }
    }

    #[must_use]
    pub fn effective_pin(&self, group: &GroupState) -> PinState {
        match group.panel_expansion {
            ExpansionState::Expanded => PinState::Pinned,
            ExpansionState::Collapsed => self.configured_pin(),
        }
    }

    fn configured_pin(&self) -> PinState {
        match self.pinning {
            IndicatorPinning::ForcedByConfig { .. } => PinState::Pinned,
            IndicatorPinning::Pinnable | IndicatorPinning::Unpinnable => self.pin,
        }
    }

    #[must_use]
    pub const fn presence(&self, group: &GroupState) -> MenuPresence {
        match self.focus {
            RowFocus::Focused => MenuPresence::Focused,
            RowFocus::Elsewhere => group.focus.unfocused_rows,
        }
    }

    #[must_use]
    pub fn opening(&self, group: &GroupState) -> NodeOpening {
        self.presence(group).opening()
    }

    #[must_use]
    pub fn liveness(&self, group: &GroupState) -> Liveness {
        let kept_on_panel = match self.effective_pin(group) {
            PinState::Pinned => KeptOnPanel::Kept,
            PinState::Unpinned => KeptOnPanel::Dropped,
        };
        self.presence(group).liveness(kept_on_panel)
    }

    #[must_use]
    pub fn panel_item<'node, Message: From<NodeStateMessage> + 'static>(
        &self,
        indicator_path: &IndicatorPath,
        element: Element<'node, Message>,
    ) -> Element<'node, Message> {
        let duration = match self.pinning {
            IndicatorPinning::ForcedByConfig { setting_path } => {
                PanelPinDuration::ForcedByConfig { setting_path }
            }
            IndicatorPinning::Pinnable | IndicatorPinning::Unpinnable => {
                PanelPinDuration::Permanent
            }
        };
        let target = match self.configured_pin() {
            PinState::Pinned => HoverTarget::PinnedOnPanel(Box::new(PanelPin {
                menu: (&GroupPath::from(indicator_path)).into(),
                entry: GroupMenuPin::Item(indicator_path.clone()),
                duration,
            })),
            PinState::Unpinned => HoverTarget::Node(NodeKey::Row(indicator_path.clone())),
        };
        hoverable(NestedMenuOpenTrigger::Hover, element, target, |hover| {
            Message::from(NodeStateMessage::Hovered(hover))
        })
    }

    #[must_use]
    pub fn menu_item<'node, Message: From<NodeStateMessage> + Clone + 'static>(
        &self,
        indicator_path: &IndicatorPath,
        element: Element<'node, Message>,
        group: &GroupState,
    ) -> MenuItem<'node, Message> {
        let anchor_key = indicator_path.clone();
        let inspected = Message::from(NodeStateMessage::Inspected(indicator_path.clone()));
        MenuItem::new(element, self.emphasis(group))
            .selected_by(inspected.clone())
            .wrapped(move |row| {
                mouse_area(anchor_marker(row, anchor_key))
                    .on_enter(inspected)
                    .into()
            })
    }

    #[must_use]
    pub fn emphasis(&self, group: &GroupState) -> MenuRowEmphasis {
        match self.presence(group) {
            MenuPresence::Focused => MenuRowEmphasis::Selected,
            MenuPresence::Hidden | MenuPresence::Shown | MenuPresence::Expanded => {
                MenuRowEmphasis::Plain
            }
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        indicator_path: &IndicatorPath,
        config: &Config,
    ) -> RowToggles<'node, Message> {
        toggle_slots(
            config,
            BellSlot::Absent,
            self.pinning,
            self.pin,
            GroupMenuPin::Item(indicator_path.clone()),
        )
    }

    pub fn observed<Message: From<NodeStateMessage> + Send + 'static>(
        &mut self,
        severity: Severity,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Message> {
        let highlight_duration = config.menus.recovery_highlight;
        match self.recovery.observe(severity, highlight_duration, clock) {
            RecoveryChange::Unchanged => NodeAction::None,
            RecoveryChange::JustRecovered => NodeAction::Run(Task::perform(
                async move { sleep(highlight_duration).await },
                |()| Message::from(NodeStateMessage::RecoveryHighlightElapsed),
            )),
        }
    }
}
