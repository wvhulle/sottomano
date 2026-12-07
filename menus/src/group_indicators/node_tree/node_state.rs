use std::{borrow::Cow, sync::Arc};

use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, NestedMenuOpenTrigger, anchor_marker},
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
        HoverCardMessage, HoverTarget, IndicatorKey,
        hover_card_body::hover_card_source_delivery::AlertWatch, hoverable,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    menu_handles::{
        menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
        node_key::NodeKey,
    },
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBusLink;
use sottomano_toml_config::Config;

use super::{Liveness, NodeAction, NodeAlerts, NodeOpening, node_value::AlertDeclaration};
use crate::{
    group_indicators::{
        indicator_alert::{NodeAlert, ToastMessages},
        indicator_controls::IndicatorPinning,
    },
    group_menus::group_menu_state::{
        StoredNodeStates, family_topic,
        sqlite_node_states::{NodeStateSave, persisted},
    },
    panel_menus::menu_update::ShellRequest,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSetting {
    pub pin: PinState,
    pub watch: WatchSetting,
    pub opening: NodeOpening,
    pub open_row: OpenRow,
    pub carded_row: OpenRow,
    pub panel_expansion: ExpansionState,
    pub addressed: AddressedChange,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AddressedChange {
    #[default]
    Nothing,
    Row {
        key: IndicatorKey,
        change: NodeStateChange,
    },
}

impl Default for GroupSetting {
    fn default() -> Self {
        Self {
            pin: PinState::Unpinned,
            watch: WatchSetting::Unset,
            opening: NodeOpening::Closed,
            open_row: OpenRow::Closed,
            carded_row: OpenRow::Closed,
            panel_expansion: ExpansionState::Collapsed,
            addressed: AddressedChange::Nothing,
        }
    }
}

#[derive(Debug, Clone)]
pub enum NodeStateMessage {
    Change(NodeStateChange),
    Restore(Arc<StoredNodeStates>),
    Inherit(GroupSetting),
    Opening(NodeOpening),
    Focus(MenuFocus),
    CardShown(MenuFocus),
    CollapsePanelGroups,
    Buses(DesktopBusLink),
    Addressed(NodeTarget, NodeStateChange),
    Hovered(HoverCardMessage),
    Inspected(IndicatorKey),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeTarget {
    Row(IndicatorKey),
    Group(IndicatorGroupIdentity),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuFocus {
    Closed,
    Group(IndicatorGroupIdentity),
    Row(IndicatorKey),
}

impl From<NodeStateChange> for NodeStateMessage {
    fn from(change: NodeStateChange) -> Self {
        NodeStateMessage::Change(change)
    }
}

#[derive(Debug, Clone)]
pub struct IndicatorState {
    pub key: IndicatorKey,
    pub pin: PinState,
    pub watch: WatchSetting,
    pub inherited: GroupSetting,
    pub opening: NodeOpening,
    pub card: NodeOpening,
    pub pinning: IndicatorPinning,
    pub default_watch: AlertWatch,
    pub alerting: AlertDeclaration,
}

impl From<IndicatorKey> for IndicatorState {
    fn from(key: IndicatorKey) -> Self {
        Self {
            key,
            pin: PinState::Unpinned,
            watch: WatchSetting::Unset,
            inherited: GroupSetting::default(),
            opening: NodeOpening::Closed,
            card: NodeOpening::Closed,
            pinning: IndicatorPinning::Pinnable,
            default_watch: AlertWatch::Unwatched,
            alerting: AlertDeclaration::Undeclared,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OpenRow {
    #[default]
    Closed,
    Open(IndicatorKey),
}

#[derive(Debug, Clone)]
pub struct GroupState {
    pub identity: IndicatorGroupIdentity,
    pub pin: PinState,
    pub watch: WatchSetting,
    pub expansion: ExpansionState,
    pub open_row: OpenRow,
    pub carded: MenuFocus,
    pub panel_expansion: ExpansionState,
    pub addressed: AddressedChange,
    pub alerting: AlertDeclaration,
}

impl From<IndicatorGroupIdentity> for GroupState {
    fn from(identity: IndicatorGroupIdentity) -> Self {
        Self {
            identity,
            pin: PinState::Unpinned,
            watch: WatchSetting::Unset,
            expansion: ExpansionState::default(),
            open_row: OpenRow::Closed,
            carded: MenuFocus::Closed,
            panel_expansion: ExpansionState::Collapsed,
            addressed: AddressedChange::Nothing,
            alerting: AlertDeclaration::Undeclared,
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
    emphasis: MenuRowEmphasis,
    alerting: AlertDeclaration,
    watch: AlertWatch,
    pinning: IndicatorPinning,
    pin: PinState,
    pin_entry: GroupMenuPin,
) -> [Element<'node, Message>; 2] {
    let icon_size_px = config.theme.font.icon_size_px;
    let empty_slot = || Space::new().width(icon_size_px).height(icon_size_px).into();
    let bell_slot = match alerting {
        AlertDeclaration::Undeclared => empty_slot(),
        AlertDeclaration::Declared => {
            let (bell_glyph, bell_color) = match watch {
                AlertWatch::Watched => (Phosphor::BellRinging(Weight::Fill), emphasis.text_color()),
                AlertWatch::Unwatched => (
                    Phosphor::Bell(Weight::Regular),
                    emphasis.secondary_glyph_color(),
                ),
            };
            glyph_button(
                bell_glyph,
                icon_size_px,
                bell_color,
                Message::from(NodeStateMessage::Change(NodeStateChange::SetWatch(
                    watch.toggled(),
                ))),
            )
        }
    };
    let pin_slot = match (pinning, pin) {
        (IndicatorPinning::Unpinnable, _) => empty_slot(),
        (IndicatorPinning::ForcedByConfig { .. }, _) => {
            IconGlyph::from(Phosphor::LockSimple(Weight::Fill))
                .view(icon_size_px, emphasis.text_color())
        }
        (IndicatorPinning::Pinnable, PinState::Pinned) => anchor_marker(
            glyph_button(
                Phosphor::PushPin(Weight::Fill),
                icon_size_px,
                emphasis.text_color(),
                Message::from(NodeStateMessage::Change(NodeStateChange::TogglePin)),
            ),
            pin_entry,
        ),
        (IndicatorPinning::Pinnable, PinState::Unpinned) => anchor_marker(
            glyph_button(
                Phosphor::PushPin(Weight::Regular),
                icon_size_px,
                emphasis.secondary_glyph_color(),
                Message::from(NodeStateMessage::Change(NodeStateChange::TogglePin)),
            ),
            pin_entry,
        ),
    };
    [bell_slot, pin_slot]
}

impl IndicatorState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        message: NodeStateMessage,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Hovered(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            NodeStateMessage::Inspected(key) => NodeAction::Shell(ShellRequest::InspectRow(key)),
            message => NodeAction::Run(self.updated(message)),
        }
    }

    fn updated<Message: Send + 'static>(&mut self, message: NodeStateMessage) -> Task<Message> {
        match message {
            NodeStateMessage::Change(NodeStateChange::TogglePin) => {
                self.pin = self.pin.toggled();
                persisted(NodeStateSave::row_pin(self.key.clone(), self.pin))
            }
            NodeStateMessage::Change(NodeStateChange::SetWatch(watch)) => {
                self.watch = WatchSetting::Set(watch);
                persisted(NodeStateSave::row_watch(self.key.clone(), watch))
            }
            NodeStateMessage::Restore(stored) => {
                self.restore_from(&stored);
                Task::none()
            }
            NodeStateMessage::Inherit(setting) => {
                let watch_changed = setting.watch != self.inherited.watch;
                self.opening = match &setting.open_row {
                    OpenRow::Open(key) if *key == self.key => NodeOpening::Opened,
                    OpenRow::Open(_) | OpenRow::Closed => NodeOpening::Closed,
                };
                self.card = match &setting.carded_row {
                    OpenRow::Open(key) if *key == self.key => NodeOpening::Opened,
                    OpenRow::Open(_) | OpenRow::Closed => NodeOpening::Closed,
                };
                let addressed_change = match &setting.addressed {
                    AddressedChange::Row { key, change } if *key == self.key => {
                        self.updated(NodeStateMessage::Change(*change))
                    }
                    AddressedChange::Row { .. } | AddressedChange::Nothing => Task::none(),
                };
                self.inherited = setting;
                let cleared_watch = match (watch_changed, self.watch) {
                    (true, WatchSetting::Set(_)) => {
                        self.watch = WatchSetting::Unset;
                        persisted(NodeStateSave::cleared_watch(self.key.clone()))
                    }
                    (false, _) | (true, WatchSetting::Unset) => Task::none(),
                };
                Task::batch([addressed_change, cleared_watch])
            }
            NodeStateMessage::Opening(opening) => {
                self.opening = opening;
                Task::none()
            }
            NodeStateMessage::Addressed(NodeTarget::Row(key), change) if key == self.key => {
                self.updated(NodeStateMessage::Change(change))
            }
            NodeStateMessage::Change(NodeStateChange::TogglePanelExpansion)
            | NodeStateMessage::CollapsePanelGroups
            | NodeStateMessage::Buses(_)
            | NodeStateMessage::Addressed(..)
            | NodeStateMessage::Hovered(_)
            | NodeStateMessage::Inspected(_) => Task::none(),
            NodeStateMessage::CardShown(carded) => {
                self.card = match carded {
                    MenuFocus::Row(key) if key == self.key => NodeOpening::Opened,
                    MenuFocus::Row(_) | MenuFocus::Group(_) | MenuFocus::Closed => {
                        NodeOpening::Closed
                    }
                };
                Task::none()
            }
            NodeStateMessage::Focus(focus) => {
                self.opening = match focus {
                    MenuFocus::Row(key) if key == self.key => NodeOpening::Opened,
                    MenuFocus::Row(_) | MenuFocus::Group(_) | MenuFocus::Closed => {
                        NodeOpening::Closed
                    }
                };
                Task::none()
            }
        }
    }

    pub fn restore_from(&mut self, stored: &StoredNodeStates) {
        self.pin = stored.row_pin(&self.key);
        self.watch = stored.row_watch(&self.key);
    }

    #[must_use]
    pub fn effective_pin(&self) -> PinState {
        match self.inherited.panel_expansion {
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
    pub fn effective_watch(&self) -> AlertWatch {
        let forced_pin = self.configured_pin();
        match (self.watch, self.inherited.watch) {
            (WatchSetting::Set(watch), _) | (WatchSetting::Unset, WatchSetting::Set(watch)) => {
                watch
            }
            (WatchSetting::Unset, WatchSetting::Unset)
                if [self.pin, self.inherited.pin, forced_pin].contains(&PinState::Pinned) =>
            {
                AlertWatch::Watched
            }
            (WatchSetting::Unset, WatchSetting::Unset) => self.default_watch,
        }
    }

    #[must_use]
    pub fn liveness(&self) -> Liveness {
        if self.card == NodeOpening::Opened {
            return Liveness::Open;
        }
        match (
            self.opening,
            self.inherited.opening,
            self.effective_pin(),
            self.effective_watch(),
        ) {
            (NodeOpening::Opened, _, _, _) | (_, NodeOpening::Opened, _, _) => Liveness::Open,
            (_, _, PinState::Pinned, _) => Liveness::Pinned,
            (_, _, PinState::Unpinned, AlertWatch::Watched) => Liveness::Watched,
            (_, _, PinState::Unpinned, AlertWatch::Unwatched) => Liveness::Closed,
        }
    }

    #[must_use]
    pub fn panel_item<'node, Message: From<NodeStateMessage> + 'static>(
        &self,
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
                menu: family_topic(self.key.group.family),
                entry: GroupMenuPin::Item(self.key.clone()),
                duration,
            })),
            PinState::Unpinned => HoverTarget::Node(NodeKey::Row(self.key.clone())),
        };
        hoverable(NestedMenuOpenTrigger::Hover, element, target, |hover| {
            Message::from(NodeStateMessage::Hovered(hover))
        })
    }

    #[must_use]
    pub fn menu_item<'node, Message: From<NodeStateMessage> + Clone + 'static>(
        &self,
        element: Element<'node, Message>,
    ) -> MenuItem<'node, Message> {
        let anchor_key = self.key.clone();
        let inspected = Message::from(NodeStateMessage::Inspected(self.key.clone()));
        MenuItem::new(element, self.emphasis()).wrapped(move |row| {
            mouse_area(anchor_marker(row, anchor_key))
                .on_enter(inspected)
                .into()
        })
    }

    #[must_use]
    pub fn emphasis(&self) -> MenuRowEmphasis {
        match self.opening {
            NodeOpening::Opened => MenuRowEmphasis::Selected,
            NodeOpening::Closed => MenuRowEmphasis::Plain,
        }
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        config: &Config,
    ) -> [Element<'node, Message>; 2] {
        toggle_slots(
            config,
            self.emphasis(),
            self.alerting,
            self.effective_watch(),
            self.pinning,
            self.pin,
            GroupMenuPin::Item(self.key.clone()),
        )
    }

    #[must_use]
    pub fn raised<Message: From<NodeStateMessage> + Clone + Send + 'static>(
        &self,
        alert: NodeAlert<Message>,
        name: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Message> {
        let name = Cow::from(name);
        match self.effective_watch() {
            AlertWatch::Watched => NodeAction::Alerts(NodeAlerts {
                key: self.key.clone(),
                severity: alert.declared.severity(alert.status_look),
                toasts: alert.declared.toast_requests(
                    name.clone(),
                    alert.status_look,
                    self.key.clone(),
                    ToastMessages {
                        on_body_clicked: Message::from(NodeStateMessage::Opening(
                            NodeOpening::Opened,
                        )),
                        on_muted: Message::from(NodeStateMessage::Change(
                            NodeStateChange::SetWatch(AlertWatch::Unwatched),
                        )),
                    },
                    config.calendar.locale,
                    clock,
                ),
                lines: alert
                    .declared
                    .alert_lines(&name, self.key.clone(), AlertWatch::Watched),
            }),
            AlertWatch::Unwatched => NodeAction::Alerts(NodeAlerts::cleared(self.key.clone())),
        }
    }
}

impl GroupState {
    pub fn update<Message: Send + 'static>(
        &mut self,
        message: NodeStateMessage,
    ) -> NodeAction<Message> {
        match message {
            NodeStateMessage::Hovered(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            NodeStateMessage::Inspected(key) => NodeAction::Shell(ShellRequest::InspectRow(key)),
            message => NodeAction::Run(self.updated(message)),
        }
    }

    fn updated<Message: Send + 'static>(&mut self, message: NodeStateMessage) -> Task<Message> {
        self.addressed = AddressedChange::Nothing;
        match message {
            NodeStateMessage::Addressed(NodeTarget::Group(identity), change)
                if identity == self.identity =>
            {
                self.updated(NodeStateMessage::Change(change))
            }
            NodeStateMessage::Addressed(NodeTarget::Row(key), change)
                if key.group == self.identity =>
            {
                self.addressed = AddressedChange::Row { key, change };
                Task::none()
            }
            NodeStateMessage::Addressed(..)
            | NodeStateMessage::Buses(_)
            | NodeStateMessage::Hovered(_)
            | NodeStateMessage::Inspected(_) => Task::none(),
            NodeStateMessage::Change(NodeStateChange::TogglePin) => {
                self.pin = self.pin.toggled();
                persisted(NodeStateSave::group_pin(self.identity.clone(), self.pin))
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
                persisted(NodeStateSave::group_watch(self.identity.clone(), watch))
            }
            NodeStateMessage::Restore(stored) => {
                self.pin = stored.group_pin(&self.identity);
                self.watch = stored.group_watch(&self.identity);
                Task::none()
            }
            NodeStateMessage::Opening(opening) => {
                self.expansion = match opening {
                    NodeOpening::Opened => ExpansionState::Expanded,
                    NodeOpening::Closed => ExpansionState::Collapsed,
                };
                Task::none()
            }
            NodeStateMessage::Focus(focus) => {
                (self.expansion, self.open_row) = match focus {
                    MenuFocus::Group(identity) if identity == self.identity => {
                        (ExpansionState::Expanded, OpenRow::Closed)
                    }
                    MenuFocus::Row(key) if key.group == self.identity => {
                        (ExpansionState::Expanded, OpenRow::Open(key))
                    }
                    MenuFocus::Group(_) | MenuFocus::Row(_) | MenuFocus::Closed => {
                        (ExpansionState::Collapsed, OpenRow::Closed)
                    }
                };
                Task::none()
            }
            NodeStateMessage::CardShown(carded) => {
                self.carded = match carded {
                    MenuFocus::Group(identity) if identity == self.identity => {
                        MenuFocus::Group(identity)
                    }
                    MenuFocus::Row(key) if key.group == self.identity => MenuFocus::Row(key),
                    MenuFocus::Group(_) | MenuFocus::Row(_) | MenuFocus::Closed => {
                        MenuFocus::Closed
                    }
                };
                Task::none()
            }
            NodeStateMessage::Inherit(_) => Task::none(),
        }
    }

    #[must_use]
    pub fn opening(&self) -> NodeOpening {
        match self.expansion {
            ExpansionState::Expanded => NodeOpening::Opened,
            ExpansionState::Collapsed => NodeOpening::Closed,
        }
    }

    #[must_use]
    pub fn liveness(&self) -> Liveness {
        if matches!(self.carded, MenuFocus::Group(_)) {
            return Liveness::Open;
        }
        match (self.opening(), self.pin) {
            (NodeOpening::Opened, _) => Liveness::Open,
            (NodeOpening::Closed, PinState::Pinned) => Liveness::Pinned,
            (NodeOpening::Closed, PinState::Unpinned) => Liveness::Closed,
        }
    }

    #[must_use]
    pub fn setting(&self) -> GroupSetting {
        GroupSetting {
            pin: self.pin,
            watch: self.watch,
            opening: self.opening(),
            open_row: self.open_row.clone(),
            carded_row: match &self.carded {
                MenuFocus::Row(key) => OpenRow::Open(key.clone()),
                MenuFocus::Group(_) | MenuFocus::Closed => OpenRow::Closed,
            },
            panel_expansion: self.panel_expansion,
            addressed: self.addressed.clone(),
        }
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
                menu: family_topic(self.identity.family),
                entry: GroupMenuPin::Group(self.identity.clone()),
                duration: PanelPinDuration::Permanent,
            })),
            |hover| Message::from(NodeStateMessage::Hovered(hover)),
        )
    }

    #[must_use]
    pub fn toggles<'node, Message: From<NodeStateMessage> + Clone + 'node>(
        &self,
        config: &Config,
        emphasis: MenuRowEmphasis,
    ) -> [Element<'node, Message>; 2] {
        let watch = match self.watch {
            WatchSetting::Set(watch) => watch,
            WatchSetting::Unset => AlertWatch::Unwatched,
        };
        toggle_slots(
            config,
            emphasis,
            self.alerting,
            watch,
            IndicatorPinning::Pinnable,
            self.pin,
            GroupMenuPin::Group(self.identity.clone()),
        )
    }

    #[must_use]
    pub fn headline_row<'name>(
        &self,
        row: &'name NodeName,
        headline: &'name NodeName,
    ) -> &'name NodeName {
        if row.to_string() == self.identity.family.title() {
            headline
        } else {
            row
        }
    }

    #[must_use]
    pub fn row_key(&self, name: NodeName) -> IndicatorKey {
        IndicatorKey {
            group: self.identity.clone(),
            name: (&name).into(),
        }
    }
}
