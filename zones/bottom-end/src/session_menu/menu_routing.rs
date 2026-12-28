use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, ChildEvent, DrawPlacement, KeyedChildEvent, Liveness, NodeAction,
    NodeStateMessage, PanelNode, change_groups, panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    menu_handles::{menu_group_keys::SessionGroupKey, node_key::NodeKey},
};
use sottomano_system_readings::desktop_windows_apps::status_notifier_tray::TrayUpdate;
use sottomano_toml_config::Config;

use super::{
    SessionInput, SessionMenu, SessionParentState,
    clipboard_group::ClipboardMessage,
    idle_pause_groups::{IdleChainState, IdlePauseMessage},
    login_session_group::LoginSessionMessage,
    tray_group::TrayMessage,
};

#[derive(Debug, Clone)]
pub enum SessionMenuMessage {
    Clipboard(ClipboardMessage),
    IdlePause(IdlePauseMessage),
    LoginSession(LoginSessionMessage),
    Tray(TrayMessage),
    Shared(NodeStateMessage),
}

impl SessionMenu {
    pub fn load() -> Task<SessionMenuMessage> {
        IdleChainState::load().map(SessionMenuMessage::IdlePause)
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        parent_state: SessionParentState<'node>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SessionMenuMessage>> {
        self.group_cascades(
            self.input(parent_state, config),
            config,
            clock,
            layout,
            open_submenus,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        parent_state: SessionParentState<'_>,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.input(parent_state, config), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    fn close_hidden_timers(&mut self) {
        if self[SessionGroupKey::IdlePause].menu_reading_liveness() != Liveness::Open {
            self.idle_control.chain_state.close_all_timers();
        }
    }

    fn tray_changed(
        &mut self,
        message: TrayMessage,
        parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionMenuMessage> {
        match message {
            TrayMessage::Update(update @ TrayUpdate::Items(_)) => {
                self.tray.receive(update, clock);
                self.reading_changed(SessionGroupKey::Tray, parent_state, config, clock)
            }
            TrayMessage::Update(update) => {
                self.tray.receive(update, clock);
                NodeAction::None
            }
            TrayMessage::Send { command, token } => NodeAction::from(
                self.tray
                    .command(command, token)
                    .map(SessionMenuMessage::Tray),
            ),
            TrayMessage::MenuItemClicked {
                address,
                menu_path,
                id,
            } => self
                .tray
                .menu_item_clicked(address, menu_path, id)
                .map(SessionMenuMessage::Tray),
            message @ (TrayMessage::Indicator(_) | TrayMessage::State(_)) => self.group_update(
                SessionGroupKey::Tray,
                SessionMenuMessage::Tray(message),
                parent_state,
                config,
                clock,
            ),
        }
    }

    fn idle_pause_changed(
        &mut self,
        message: IdlePauseMessage,
        parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionMenuMessage> {
        match message {
            message @ (IdlePauseMessage::State(_)
            | IdlePauseMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::State(_),
                ..
            })) => {
                let updated = self.group_update(
                    SessionGroupKey::IdlePause,
                    SessionMenuMessage::IdlePause(message),
                    parent_state,
                    config,
                    clock,
                );
                self.close_hidden_timers();
                updated
            }
            message @ IdlePauseMessage::SleepObstacles(_) => {
                let rearmed = self
                    .idle_control
                    .update(message, clock)
                    .map(SessionMenuMessage::IdlePause);
                let changed =
                    self.reading_changed(SessionGroupKey::IdlePause, parent_state, config, clock);
                NodeAction::Batch(vec![rearmed, changed])
            }
            message => self
                .idle_control
                .update(message, clock)
                .map(SessionMenuMessage::IdlePause),
        }
    }

    fn reading_changed(
        &mut self,
        key: SessionGroupKey,
        parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionMenuMessage> {
        let input = SessionInput {
            chain_state: &self.idle_control.chain_state,
            tray: &self.tray,
            tray_config: &config.panel_menus.session.tray,
            icon_catalog: parent_state.icon_catalog,
            window_placement: parent_state.window_placement,
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.menu_reading_changed(key, input, config, clock),
            None => NodeAction::None,
        }
    }

    fn group_update(
        &mut self,
        key: SessionGroupKey,
        message: SessionMenuMessage,
        parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionMenuMessage> {
        let input = SessionInput {
            chain_state: &self.idle_control.chain_state,
            tray: &self.tray,
            tray_config: &config.panel_menus.session.tray,
            icon_catalog: parent_state.icon_catalog,
            window_placement: parent_state.window_placement,
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }
}

impl PanelNode for SessionMenu {
    type Message = SessionMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = SessionParentState<'parent>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        parent_state: SessionParentState<'node>,
    ) -> Element<'node, SessionMenuMessage> {
        let input = self.input(parent_state, config);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    input,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(self.group_views(input, config, clock, placement))
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: SessionMenuMessage,
        config: &Config,
        clock: Clock,
        parent_state: SessionParentState<'_>,
    ) -> NodeAction<SessionMenuMessage> {
        match message {
            message @ SessionMenuMessage::Clipboard(_) => self.group_update(
                SessionGroupKey::Clipboard,
                message,
                parent_state,
                config,
                clock,
            ),
            message @ SessionMenuMessage::LoginSession(_) => self.group_update(
                SessionGroupKey::LoginSession,
                message,
                parent_state,
                config,
                clock,
            ),
            SessionMenuMessage::IdlePause(message) => {
                self.idle_pause_changed(message, parent_state, config, clock)
            }
            SessionMenuMessage::Tray(message) => {
                self.tray_changed(message, parent_state, config, clock)
            }
            SessionMenuMessage::Shared(shared) => {
                self.idle_control.adopt_buses(&shared);
                self.tray.session_bus.adopt(&shared);
                let input = SessionInput {
                    chain_state: &self.idle_control.chain_state,
                    tray: &self.tray,
                    tray_config: &config.panel_menus.session.tray,
                    icon_catalog: parent_state.icon_catalog,
                    window_placement: parent_state.window_placement,
                };
                let changed = change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
                self.close_hidden_timers();
                changed
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        parent_state: SessionParentState<'_>,
    ) -> Subscription<SessionMenuMessage> {
        Subscription::batch([
            self.idle_control
                .subscription(config)
                .map(SessionMenuMessage::IdlePause),
            self.tray.subscription().map(SessionMenuMessage::Tray),
            self.group_subscriptions(self.input(parent_state, config), config),
        ])
    }
}
