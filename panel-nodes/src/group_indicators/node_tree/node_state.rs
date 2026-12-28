use std::{borrow::Cow, fmt::Display, sync::Arc};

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
        HoverCardMessage, HoverTarget, IndicatorKey, hover_card_body::shown_hover_card::AlertWatch,
        hoverable,
    },
    indicator_group_key::{IndicatorGroupKey, NodeName},
    menu_handles::{
        menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
        node_key::NodeKey,
    },
    notification_toasts::ongoing_toast::ToastPanelPin,
    shell_theme::alert_recovery::{RecoveryChange, RecoveryHighlight},
};
use sottomano_toml_config::{Config, severity::Severity};
use tokio::time::sleep;

use super::{
    AlertRecovery, BusConnectionChange, Liveness, NodeAction, NodeOpening, RaisedAlert,
    RestoredStates,
};
use crate::{
    group_indicators::{indicator_alert::NodeAlert, indicator_controls::IndicatorPinning},
    group_menus::group_menu_state::{
        GroupMenuTopic, StoredNodeStates, family_topic,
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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AddressedChange {
    #[default]
    Nothing,
    Row {
        key: IndicatorKey,
        change: NodeStateChange,
    },
    GroupWatchSet,
}

#[derive(Debug, Clone)]
pub enum NodeStateMessage {
    Change(NodeStateChange),
    Restore(Arc<StoredNodeStates>),
    GroupChanged,
    Focus(MenuFocus),
    CollapsePanelGroups,
    BusConnectionChanged(BusConnectionChange),
    Addressed(NodeTarget, NodeStateChange),
    Hovered(HoverCardMessage),
    Inspected(IndicatorKey),
    RecoveryHighlightElapsed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeTarget {
    Row(IndicatorKey),
    Group(IndicatorGroupKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuFocus {
    Closed,
    Menu(GroupMenuTopic),
    Group(IndicatorGroupKey),
    Row(IndicatorKey),
    PanelCard(GroupMenuPin),
}

impl MenuFocus {
    fn topic(&self) -> Option<GroupMenuTopic> {
        match self {
            MenuFocus::Closed | MenuFocus::PanelCard(_) => None,
            MenuFocus::Menu(topic) => Some(*topic),
            MenuFocus::Group(group_key) => Some(family_topic(group_key.family)),
            MenuFocus::Row(key) => Some(family_topic(key.group.family)),
        }
    }

    fn presence_of_group(&self, group: &IndicatorGroupKey) -> MenuPresence {
        match self {
            MenuFocus::Group(group_key) | MenuFocus::PanelCard(GroupMenuPin::Group(group_key))
                if group_key == group =>
            {
                MenuPresence::Focused
            }
            MenuFocus::Row(key) if key.group == *group => MenuPresence::Expanded,
            focus if focus.topic() == Some(family_topic(group.family)) => MenuPresence::Shown,
            _ => MenuPresence::Hidden,
        }
    }

    fn presence_of_row(&self, row: &IndicatorKey) -> MenuPresence {
        match self {
            MenuFocus::Row(key) | MenuFocus::PanelCard(GroupMenuPin::Item(key)) if key == row => {
                MenuPresence::Focused
            }
            MenuFocus::Row(key) if key.group == row.group => MenuPresence::Expanded,
            MenuFocus::Group(group_key) if *group_key == row.group => MenuPresence::Expanded,
            focus if focus.topic() == Some(family_topic(row.group.family)) => MenuPresence::Shown,
            _ => MenuPresence::Hidden,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPresence {
    Hidden,
    Shown,
    Expanded,
    Focused,
}

impl MenuPresence {
    #[must_use]
    pub const fn opening(self) -> NodeOpening {
        match self {
            MenuPresence::Expanded | MenuPresence::Focused => NodeOpening::Opened,
            MenuPresence::Hidden | MenuPresence::Shown => NodeOpening::Closed,
        }
    }

    const fn liveness(self, kept_on_panel: KeptOnPanel) -> Liveness {
        match (self, kept_on_panel) {
            (MenuPresence::Expanded | MenuPresence::Focused, _) => Liveness::Open,
            (MenuPresence::Shown, _) | (MenuPresence::Hidden, KeptOnPanel::Kept) => Liveness::Shown,
            (MenuPresence::Hidden, KeptOnPanel::Dropped) => Liveness::Closed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeptOnPanel {
    Kept,
    Dropped,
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
}

#[derive(Debug, Clone)]
pub struct ToastingState {
    pub indicator: IndicatorState,
    pub watch: WatchSetting,
    pub default_watch: AlertWatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BellSlot {
    Absent,
    Shown(AlertWatch),
}

impl Default for IndicatorState {
    fn default() -> Self {
        Self {
            pin: PinState::Unpinned,
            pinning: IndicatorPinning::Pinnable,
            recovery: AlertRecovery::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GroupState {
    pub key: IndicatorGroupKey,
    pub pin: PinState,
    pub watch: WatchSetting,
    pub focus: MenuFocus,
    pub panel_expansion: ExpansionState,
    pub addressed: AddressedChange,
    pub restored: RestoredStates,
}

impl From<IndicatorGroupKey> for GroupState {
    fn from(key: IndicatorGroupKey) -> Self {
        Self {
            key,
            pin: PinState::Unpinned,
            watch: WatchSetting::Unset,
            focus: MenuFocus::Closed,
            panel_expansion: ExpansionState::Collapsed,
            addressed: AddressedChange::Nothing,
            restored: RestoredStates::Unrestored,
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

fn toggle_slots<'node, Message: From<NodeStateMessage> + Clone + 'node>(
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
        indicator_key: &IndicatorKey,
        message: NodeStateMessage,
        group: &GroupState,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Hovered(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            NodeStateMessage::Inspected(key) => NodeAction::Shell(ShellRequest::InspectRow(key)),
            message => self.updated(indicator_key, message, group),
        }
    }

    fn updated<Message: Send + 'static>(
        &mut self,
        indicator_key: &IndicatorKey,
        message: NodeStateMessage,
        group: &GroupState,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Change(NodeStateChange::TogglePin) => {
                self.pin = self.pin.toggled();
                NodeAction::Batch(vec![
                    persisted(NodeStateSave::pin(
                        &GroupMenuPin::Item(indicator_key.clone()),
                        self.pin,
                    ))
                    .into(),
                    NodeAction::Shell(ShellRequest::PanelPinChanged {
                        indicator: indicator_key.clone(),
                        panel_pin: self.toast_panel_pin(),
                    }),
                ])
            }
            NodeStateMessage::Restore(stored) => {
                self.restore_from(indicator_key, &stored);
                NodeAction::None
            }
            NodeStateMessage::GroupChanged => match &group.addressed {
                AddressedChange::Row { key, change } if key == indicator_key => {
                    self.updated(indicator_key, NodeStateMessage::Change(*change), group)
                }
                AddressedChange::Row { .. }
                | AddressedChange::GroupWatchSet
                | AddressedChange::Nothing => NodeAction::None,
            },
            NodeStateMessage::Addressed(NodeTarget::Row(key), change) if key == *indicator_key => {
                self.updated(indicator_key, NodeStateMessage::Change(change), group)
            }
            NodeStateMessage::Change(
                NodeStateChange::TogglePanelExpansion | NodeStateChange::SetWatch(_),
            )
            | NodeStateMessage::CollapsePanelGroups
            | NodeStateMessage::BusConnectionChanged(_)
            | NodeStateMessage::Addressed(..)
            | NodeStateMessage::Hovered(_)
            | NodeStateMessage::Inspected(_)
            | NodeStateMessage::RecoveryHighlightElapsed
            | NodeStateMessage::Focus(_) => NodeAction::None,
        }
    }

    fn toast_panel_pin(&self) -> ToastPanelPin {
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

    pub fn restore_from(&mut self, indicator_key: &IndicatorKey, stored: &StoredNodeStates) {
        let target = GroupMenuPin::Item(indicator_key.clone());
        self.pin = stored.pin(&target);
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
    pub fn presence(&self, indicator_key: &IndicatorKey, group: &GroupState) -> MenuPresence {
        group.focus.presence_of_row(indicator_key)
    }

    #[must_use]
    pub fn opening(&self, indicator_key: &IndicatorKey, group: &GroupState) -> NodeOpening {
        self.presence(indicator_key, group).opening()
    }

    #[must_use]
    pub fn liveness(&self, indicator_key: &IndicatorKey, group: &GroupState) -> Liveness {
        let kept_on_panel = match self.effective_pin(group) {
            PinState::Pinned => KeptOnPanel::Kept,
            PinState::Unpinned => KeptOnPanel::Dropped,
        };
        self.presence(indicator_key, group).liveness(kept_on_panel)
    }

    #[must_use]
    pub fn panel_item<'node, Message: From<NodeStateMessage> + 'static>(
        &self,
        indicator_key: &IndicatorKey,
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
                menu: family_topic(indicator_key.group.family),
                entry: GroupMenuPin::Item(indicator_key.clone()),
                duration,
            })),
            PinState::Unpinned => HoverTarget::Node(NodeKey::Row(indicator_key.clone())),
        };
        hoverable(NestedMenuOpenTrigger::Hover, element, target, |hover| {
            Message::from(NodeStateMessage::Hovered(hover))
        })
    }

    #[must_use]
    pub fn menu_item<'node, Message: From<NodeStateMessage> + Clone + 'static>(
        &self,
        indicator_key: &IndicatorKey,
        element: Element<'node, Message>,
        group: &GroupState,
    ) -> MenuItem<'node, Message> {
        let anchor_key = indicator_key.clone();
        let inspected = Message::from(NodeStateMessage::Inspected(indicator_key.clone()));
        MenuItem::new(element, self.emphasis(indicator_key, group))
            .selected_by(inspected.clone())
            .wrapped(move |row| {
                mouse_area(anchor_marker(row, anchor_key))
                    .on_enter(inspected)
                    .into()
            })
    }

    #[must_use]
    pub fn emphasis(&self, indicator_key: &IndicatorKey, group: &GroupState) -> MenuRowEmphasis {
        match self.presence(indicator_key, group) {
            MenuPresence::Focused => MenuRowEmphasis::Selected,
            MenuPresence::Hidden | MenuPresence::Shown | MenuPresence::Expanded => {
                MenuRowEmphasis::Plain
            }
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        indicator_key: &IndicatorKey,
        config: &Config,
    ) -> RowToggles<'node, Message> {
        toggle_slots(
            config,
            BellSlot::Absent,
            self.pinning,
            self.pin,
            GroupMenuPin::Item(indicator_key.clone()),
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

impl ToastingState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        indicator_key: &IndicatorKey,
        message: NodeStateMessage,
        group: &GroupState,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Change(NodeStateChange::SetWatch(watch)) => {
                self.watch_set(indicator_key, watch)
            }
            NodeStateMessage::Addressed(NodeTarget::Row(key), NodeStateChange::SetWatch(watch))
                if key == *indicator_key =>
            {
                self.watch_set(indicator_key, watch)
            }
            NodeStateMessage::Restore(stored) => {
                self.restore_from(indicator_key, &stored);
                self.watch_changed(indicator_key, group)
            }
            NodeStateMessage::GroupChanged => match (&group.addressed, self.watch) {
                (
                    AddressedChange::Row {
                        key,
                        change: NodeStateChange::SetWatch(watch),
                    },
                    _,
                ) if key == indicator_key => self.watch_set(indicator_key, *watch),
                (AddressedChange::GroupWatchSet, WatchSetting::Set(_)) => {
                    self.watch = WatchSetting::Unset;
                    NodeAction::Batch(vec![
                        persisted(NodeStateSave::watch(
                            &GroupMenuPin::Item(indicator_key.clone()),
                            self.watch,
                        ))
                        .into(),
                        self.watch_changed(indicator_key, group),
                    ])
                }
                (AddressedChange::GroupWatchSet, WatchSetting::Unset) => {
                    self.watch_changed(indicator_key, group)
                }
                (AddressedChange::Row { .. } | AddressedChange::Nothing, _) => self
                    .indicator
                    .update(indicator_key, NodeStateMessage::GroupChanged, group),
            },
            message => self.indicator.update(indicator_key, message, group),
        }
    }

    fn watch_set<Message: Send + 'static>(
        &mut self,
        indicator_key: &IndicatorKey,
        watch: AlertWatch,
    ) -> NodeAction<Message> {
        self.watch = WatchSetting::Set(watch);
        NodeAction::Batch(vec![
            persisted(NodeStateSave::watch(
                &GroupMenuPin::Item(indicator_key.clone()),
                self.watch,
            ))
            .into(),
            NodeAction::Shell(ShellRequest::AlertWatchChanged {
                indicator: indicator_key.clone(),
                watch,
            }),
        ])
    }

    fn watch_changed<Message>(
        &self,
        indicator_key: &IndicatorKey,
        group: &GroupState,
    ) -> NodeAction<Message> {
        NodeAction::Shell(ShellRequest::AlertWatchChanged {
            indicator: indicator_key.clone(),
            watch: self.effective_watch(group),
        })
    }

    pub fn restore_from(&mut self, indicator_key: &IndicatorKey, stored: &StoredNodeStates) {
        self.indicator.restore_from(indicator_key, stored);
        self.watch = stored.watch(&GroupMenuPin::Item(indicator_key.clone()));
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
    pub fn liveness(&self, indicator_key: &IndicatorKey, group: &GroupState) -> Liveness {
        match self.effective_watch(group) {
            AlertWatch::Watched => self
                .indicator
                .presence(indicator_key, group)
                .liveness(KeptOnPanel::Kept),
            AlertWatch::Unwatched => self.indicator.liveness(indicator_key, group),
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        indicator_key: &IndicatorKey,
        config: &Config,
        group: &GroupState,
    ) -> RowToggles<'node, Message> {
        toggle_slots(
            config,
            BellSlot::Shown(self.effective_watch(group)),
            self.indicator.pinning,
            self.indicator.pin,
            GroupMenuPin::Item(indicator_key.clone()),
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

impl GroupState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        message: NodeStateMessage,
    ) -> NodeAction<Message> {
        self.restored.update(&message);
        match message {
            NodeStateMessage::Hovered(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            NodeStateMessage::Inspected(key) => NodeAction::Shell(ShellRequest::InspectRow(key)),
            message => NodeAction::Run(self.updated(message)),
        }
    }

    fn updated<Message: Send + 'static>(&mut self, message: NodeStateMessage) -> Task<Message> {
        self.addressed = AddressedChange::Nothing;
        match message {
            NodeStateMessage::Addressed(NodeTarget::Group(group_key), change)
                if group_key == self.key =>
            {
                self.updated(NodeStateMessage::Change(change))
            }
            NodeStateMessage::Addressed(NodeTarget::Row(key), change) if key.group == self.key => {
                self.addressed = AddressedChange::Row { key, change };
                Task::none()
            }
            NodeStateMessage::Addressed(..)
            | NodeStateMessage::BusConnectionChanged(_)
            | NodeStateMessage::Hovered(_)
            | NodeStateMessage::Inspected(_)
            | NodeStateMessage::RecoveryHighlightElapsed
            | NodeStateMessage::GroupChanged => Task::none(),
            NodeStateMessage::Change(NodeStateChange::TogglePin) => {
                self.pin = self.pin.toggled();
                persisted(NodeStateSave::pin(
                    &GroupMenuPin::Group(self.key.clone()),
                    self.pin,
                ))
            }
            NodeStateMessage::Change(NodeStateChange::TogglePanelExpansion) => {
                self.panel_expansion = match self.panel_expansion {
                    ExpansionState::Expanded => ExpansionState::Collapsed,
                    ExpansionState::Collapsed => ExpansionState::Expanded,
                };
                Task::none()
            }
            NodeStateMessage::CollapsePanelGroups => {
                self.panel_expansion = ExpansionState::Collapsed;
                Task::none()
            }
            NodeStateMessage::Change(NodeStateChange::SetWatch(watch)) => {
                self.watch = WatchSetting::Set(watch);
                self.addressed = AddressedChange::GroupWatchSet;
                persisted(NodeStateSave::watch(
                    &GroupMenuPin::Group(self.key.clone()),
                    self.watch,
                ))
            }
            NodeStateMessage::Restore(stored) => {
                let target = GroupMenuPin::Group(self.key.clone());
                self.pin = stored.pin(&target);
                self.watch = stored.watch(&target);
                Task::none()
            }
            NodeStateMessage::Focus(focus) => {
                self.focus = focus;
                Task::none()
            }
        }
    }

    #[must_use]
    pub fn presence(&self) -> MenuPresence {
        self.focus.presence_of_group(&self.key)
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
        element: Element<'node, Message>,
    ) -> Element<'node, Message> {
        hoverable(
            NestedMenuOpenTrigger::Hover,
            element,
            HoverTarget::PinnedOnPanel(Box::new(PanelPin {
                menu: family_topic(self.key.family),
                entry: GroupMenuPin::Group(self.key.clone()),
                duration: PanelPinDuration::Permanent,
            })),
            |hover| Message::from(NodeStateMessage::Hovered(hover)),
        )
    }

    #[must_use]
    pub fn toggles<'node, 'rows, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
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
            GroupMenuPin::Group(self.key.clone()),
        )
    }

    #[must_use]
    pub fn headline_row<'name>(
        &self,
        row: &'name NodeName,
        headline: &'name NodeName,
    ) -> &'name NodeName {
        if row.to_string() == self.key.family.title() {
            headline
        } else {
            row
        }
    }

    #[must_use]
    pub fn indicator_key(&self, child_key: &impl Display) -> IndicatorKey {
        self.row_key(&NodeName::Named(child_key.to_string().into()))
    }

    #[must_use]
    pub fn row_key(&self, name: &NodeName) -> IndicatorKey {
        IndicatorKey {
            group: self.key.clone(),
            name: name.into(),
        }
    }
}
