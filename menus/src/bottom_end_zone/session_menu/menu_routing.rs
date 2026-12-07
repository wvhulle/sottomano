use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_toml_config::Config;

use super::{
    SessionMenu,
    idle_pause_groups::{IdlePauseGroups, IdlePauseMessage},
    login_session_group::LoginSessionMessage,
    tray_group::{TrayInput, TrayMessage},
};
use crate::group_indicators::node_tree::{
    CascadeGroup, NodeAction, NodePlace, NodeStateMessage, PanelNode,
};

#[derive(Debug, Clone)]
pub enum SessionMenuMessage {
    IdlePause(IdlePauseMessage),
    LoginSession(LoginSessionMessage),
    Tray(TrayMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct SessionMenuInput<'input> {
    pub icon_catalog: &'input IconCatalog,
    pub window_placement: &'input Placement,
    pub place: NodePlace,
}

impl SessionMenu {
    pub fn load(&self) -> Task<SessionMenuMessage> {
        IdlePauseGroups::load().map(SessionMenuMessage::IdlePause)
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        icon_catalog: &IconCatalog,
        window_placement: &Placement,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::IdleTimeouts => self.idle_pause_groups.card(config, clock, &row),
            IndicatorGroupFamily::LoginSession => {
                self.login_session_group.card(config, clock, &row)
            }
            IndicatorGroupFamily::Tray => self.tray_group.card(
                config,
                clock,
                TrayInput {
                    icon_catalog,
                    window_placement,
                    place: NodePlace::PanelItem,
                },
                &row,
            ),
            _ => None,
        }
    }
}

impl PanelNode for SessionMenu {
    type Message = SessionMenuMessage;
    type Input<'input> = SessionMenuInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: SessionMenuInput<'node>,
    ) -> Element<'node, SessionMenuMessage> {
        let place = match input.place {
            NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
            other_place => other_place,
        };
        let groups = [
            self.idle_pause_groups
                .view(config, clock, place)
                .map(SessionMenuMessage::IdlePause),
            self.login_session_group
                .view(config, clock, place)
                .map(SessionMenuMessage::LoginSession),
            self.tray_group
                .view(
                    config,
                    clock,
                    TrayInput {
                        icon_catalog: input.icon_catalog,
                        window_placement: input.window_placement,
                        place,
                    },
                )
                .map(SessionMenuMessage::Tray),
        ];
        match input.place {
            NodePlace::PanelItem | NodePlace::Handle(_) => {
                Row::with_children(groups).align_y(Alignment::Center).into()
            }
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(groups).into()
            }
        }
    }

    fn update(
        &mut self,
        message: SessionMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionMenuMessage> {
        match message {
            SessionMenuMessage::IdlePause(message) => self
                .idle_pause_groups
                .update(message, config, clock)
                .map(SessionMenuMessage::IdlePause),
            SessionMenuMessage::LoginSession(message) => self
                .login_session_group
                .update(message, config, clock)
                .map(SessionMenuMessage::LoginSession),
            SessionMenuMessage::Tray(message) => self
                .tray_group
                .update(message, config, clock)
                .map(SessionMenuMessage::Tray),
            SessionMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.idle_pause_groups
                    .update(IdlePauseMessage::State(shared.clone()), config, clock)
                    .map(SessionMenuMessage::IdlePause),
                self.login_session_group
                    .update(LoginSessionMessage::State(shared.clone()), config, clock)
                    .map(SessionMenuMessage::LoginSession),
                self.tray_group
                    .update(TrayMessage::State(shared), config, clock)
                    .map(SessionMenuMessage::Tray),
            ]),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<SessionMenuMessage> {
        Subscription::batch([
            self.idle_pause_groups
                .subscription(config)
                .map(SessionMenuMessage::IdlePause),
            self.login_session_group
                .subscription(config)
                .map(SessionMenuMessage::LoginSession),
            self.tray_group
                .subscription(config)
                .map(SessionMenuMessage::Tray),
        ])
    }
}

impl SessionMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        icon_catalog: &'node IconCatalog,
        window_placement: &'node Placement,
    ) -> Vec<CascadeGroup<'node, SessionMenuMessage>> {
        iter::once(
            CascadeGroup {
                identity: self.idle_pause_groups.state.identity.clone(),
                header: self
                    .idle_pause_groups
                    .view(config, clock, NodePlace::MenuHeader(layout)),
                rows: self.idle_pause_groups.rows_view(config, clock, layout),
            }
            .map(SessionMenuMessage::IdlePause),
        )
        .chain(iter::once(
            CascadeGroup {
                identity: self.login_session_group.state.identity.clone(),
                header: self
                    .login_session_group
                    .view(config, clock, NodePlace::MenuHeader(layout)),
                rows: self.login_session_group.rows_view(config, clock, layout),
            }
            .map(SessionMenuMessage::LoginSession),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.tray_group.state.identity.clone(),
                header: self.tray_group.view(
                    config,
                    clock,
                    TrayInput {
                        icon_catalog,
                        window_placement,
                        place: NodePlace::MenuHeader(layout),
                    },
                ),
                rows: self.tray_group.rows_view(
                    config,
                    clock,
                    TrayInput {
                        icon_catalog,
                        window_placement,
                        place: NodePlace::MenuHeader(layout),
                    },
                    layout,
                ),
            }
            .map(SessionMenuMessage::Tray),
        ))
        .collect()
    }
}
