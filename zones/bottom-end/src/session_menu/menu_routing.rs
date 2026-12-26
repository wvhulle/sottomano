use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_toml_config::Config;

use super::{
    SessionMenu,
    clipboard_group::ClipboardMessage,
    idle_pause_groups::{IdlePauseGroups, IdlePauseMessage},
    login_session_group::LoginSessionMessage,
    tray_group::{TrayFromParent, TrayMessage},
};

#[derive(Debug, Clone)]
pub enum SessionMenuMessage {
    Clipboard(ClipboardMessage),
    IdlePause(IdlePauseMessage),
    LoginSession(LoginSessionMessage),
    Tray(TrayMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct SessionMenuFromParent<'parent> {
    pub icon_catalog: &'parent IconCatalog,
    pub window_placement: &'parent Placement,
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
            IndicatorGroupFamily::Clipboard => self.clipboard_group.card(config, clock, &row),
            IndicatorGroupFamily::IdleTimeouts => self.idle_pause_groups.card(config, clock, &row),
            IndicatorGroupFamily::LoginSession => {
                self.login_session_group.card(config, clock, &row)
            }
            IndicatorGroupFamily::Tray => self.tray_group.card(
                config,
                clock,
                TrayFromParent {
                    icon_catalog,
                    window_placement,
                },
                &row,
            ),
            _ => None,
        }
    }
}

impl PanelNode for SessionMenu {
    type Message = SessionMenuMessage;
    type FromParent<'parent> = SessionMenuFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SessionMenuMessage> {
        let place = match placement {
            DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
            other_place => other_place,
        };
        let groups = [
            self.clipboard_group
                .view(config, clock, place, (), ())
                .map(SessionMenuMessage::Clipboard),
            self.idle_pause_groups
                .view(config, clock, place, (), ())
                .map(SessionMenuMessage::IdlePause),
            self.login_session_group
                .view(config, clock, place, (), ())
                .map(SessionMenuMessage::LoginSession),
            self.tray_group
                .view(
                    config,
                    clock,
                    place,
                    TrayFromParent {
                        icon_catalog: from_parent.icon_catalog,
                        window_placement: from_parent.window_placement,
                    },
                    (),
                )
                .map(SessionMenuMessage::Tray),
        ];
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(groups).align_y(Alignment::Center).into()
            }
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(groups).into()
            }
        }
    }

    fn update(
        &mut self,
        message: SessionMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SessionMenuMessage> {
        match message {
            SessionMenuMessage::Clipboard(message) => self
                .clipboard_group
                .update(message, config, clock, ())
                .map(SessionMenuMessage::Clipboard),
            SessionMenuMessage::IdlePause(message) => self
                .idle_pause_groups
                .update(message, config, clock, ())
                .map(SessionMenuMessage::IdlePause),
            SessionMenuMessage::LoginSession(message) => self
                .login_session_group
                .update(message, config, clock, ())
                .map(SessionMenuMessage::LoginSession),
            SessionMenuMessage::Tray(message) => self
                .tray_group
                .update(message, config, clock, ())
                .map(SessionMenuMessage::Tray),
            SessionMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.clipboard_group
                    .update(ClipboardMessage::State(shared.clone()), config, clock, ())
                    .map(SessionMenuMessage::Clipboard),
                self.idle_pause_groups
                    .update(IdlePauseMessage::State(shared.clone()), config, clock, ())
                    .map(SessionMenuMessage::IdlePause),
                self.login_session_group
                    .update(
                        LoginSessionMessage::State(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(SessionMenuMessage::LoginSession),
                self.tray_group
                    .update(TrayMessage::State(shared), config, clock, ())
                    .map(SessionMenuMessage::Tray),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SessionMenuMessage> {
        Subscription::batch([
            self.clipboard_group
                .subscription(config, ())
                .map(SessionMenuMessage::Clipboard),
            self.idle_pause_groups
                .subscription(config, ())
                .map(SessionMenuMessage::IdlePause),
            self.login_session_group
                .subscription(config, ())
                .map(SessionMenuMessage::LoginSession),
            self.tray_group
                .subscription(config, ())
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
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, SessionMenuMessage>> {
        iter::once(
            CascadeGroup::with_rows_when_open(
                self.clipboard_group.state.key.clone(),
                self.clipboard_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.clipboard_group.rows_view(config, clock, layout),
            )
            .map(SessionMenuMessage::Clipboard),
        )
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.idle_pause_groups.state.key.clone(),
                self.idle_pause_groups
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.idle_pause_groups.rows_view(config, clock, layout),
            )
            .map(SessionMenuMessage::IdlePause),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.login_session_group.state.key.clone(),
                self.login_session_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    (),
                ),
                open_submenus,
                || self.login_session_group.rows_view(config, clock, layout),
            )
            .map(SessionMenuMessage::LoginSession),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.tray_group.state.key.clone(),
                self.tray_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    TrayFromParent {
                        icon_catalog,
                        window_placement,
                    },
                    (),
                ),
                open_submenus,
                || {
                    self.tray_group.rows_view(
                        config,
                        clock,
                        TrayFromParent {
                            icon_catalog,
                            window_placement,
                        },
                        layout,
                    )
                },
            )
            .map(SessionMenuMessage::Tray),
        ))
        .collect()
    }
}
