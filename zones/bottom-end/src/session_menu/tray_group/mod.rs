use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        indicator_controls::IndicatorPinning,
        node_tree::{
            BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures,
            NodeStateMessage, panel_node::PanelNode,
        },
    },
    group_menus::menu_node_entries::{PressDismissal, press_dismissal},
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, layer_surfaces::ActivationTokenOutcome},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    icon_catalog::{
        drawable_icon_catalog::{DrawableIconSources, IconCatalog},
        pixmap_handles::PixmapHandles,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::tray_indicators::TrayItemKey,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;
use sottomano_system_readings::{
    desktop_windows_apps::{
        application_menu_nodes::MenuItemId,
        status_notifier_tray::{self, TrayHost, TrayItem, TrayItemsSource, TrayUpdate},
        window_edge_placement::Placement,
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::{Config, panel_menus::session_menu::tray::TrayConfig};

use self::tray_item::{TrayItemIndicator, TrayItemMessage};

mod tray_host_commands;
mod tray_item;

pub enum TrayHostConnection {
    Disconnected,
    Connected(TrayHost),
}

#[derive(Clone, Copy)]
pub struct TrayFromParent<'parent> {
    pub icon_catalog: &'parent IconCatalog,
    pub window_placement: &'parent Placement,
}

#[derive(Clone, Copy)]
pub struct TrayInput<'parent> {
    pub items: &'parent LatestSourceValue<TrayItemsSource>,
    pub icon_sources: DrawableIconSources<'parent>,
    pub window_placement: &'parent Placement,
    pub tray_config: &'parent TrayConfig,
}

pub struct TrayGroup {
    pub items: LatestSourceValue<TrayItemsSource>,
    pub pixmap_handles: PixmapHandles,
    pub host: TrayHostConnection,
    pub indicators: ChildNodes<TrayGroup>,
    pub session_bus: BusLink<SessionBus>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum TrayMessage {
    Update(TrayUpdate),
    Indicator(KeyedChildEvent<TrayItemKey, TrayItemMessage>),
    Send {
        command: TrayCommand,
        token: ActivationTokenOutcome,
    },
    MenuItemClicked {
        address: String,
        menu_path: String,
        id: MenuItemId,
    },
    State(NodeStateMessage),
}

impl Default for TrayGroup {
    fn default() -> Self {
        Self {
            items: LatestSourceValue::default(),
            pixmap_handles: PixmapHandles::default(),
            host: TrayHostConnection::Disconnected,
            indicators: ChildNodes::default(),
            session_bus: BusLink::Connecting,
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Tray)),
        }
    }
}

impl From<KeyedChildEvent<TrayItemKey, TrayItemMessage>> for TrayMessage {
    fn from(event: KeyedChildEvent<TrayItemKey, TrayItemMessage>) -> Self {
        TrayMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for TrayMessage {
    fn from(message: NodeStateMessage) -> Self {
        TrayMessage::State(message)
    }
}

impl Index<TrayItemKey> for TrayGroup {
    type Output = dyn IndicatorNode<TrayGroup>;

    fn index(&self, key: TrayItemKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for TrayGroup {
    type ChildKey = TrayItemKey;
    type Child = dyn IndicatorNode<TrayGroup>;
    type ChildMessage = TrayItemMessage;
    type ChildInput<'parent> = TrayInput<'parent>;
    type Message = TrayMessage;

    fn child_keys(&self) -> impl Iterator<Item = TrayItemKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for TrayGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Tray.title())
    }
}

impl TrayGroup {
    const fn input<'node>(
        &'node self,
        from_parent: TrayFromParent<'node>,
        config: &'node Config,
    ) -> TrayInput<'node> {
        TrayInput {
            items: &self.items,
            icon_sources: DrawableIconSources {
                icon_catalog: from_parent.icon_catalog,
                pixmap_handles: &self.pixmap_handles,
            },
            window_placement: from_parent.window_placement,
            tray_config: &config.panel_menus.session.tray,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        from_parent: TrayFromParent<'node>,
    ) -> Vec<MenuItem<'node, TrayMessage>> {
        self.indicators.menu_rows(
            self.input(from_parent, config),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: TrayFromParent<'node>,
    ) -> Element<'node, TrayMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::DotsThreeVertical(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(from_parent, config),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        from_parent: TrayFromParent<'_>,
    ) -> CardOffer {
        self.indicators
            .named_card(row, self.input(from_parent, config), config, clock)
    }

    fn reconcile_items(&mut self, items: &[TrayItem]) {
        self.indicators
            .entries
            .retain(|key, _entry| items.iter().any(|item| TrayItemKey::from(item) == *key));
        items.iter().for_each(|item| {
            let key = TrayItemKey::from(item);
            self.indicators.renew_quiet(
                &self.state,
                key.clone(),
                TrayItemIndicator::from(item.clone()),
            );
            self.indicators[key].state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
        });
    }

    fn item_request(key: TrayItemKey, message: TrayItemMessage) -> NodeAction<TrayMessage> {
        NodeAction::Shell(match message {
            TrayItemMessage::Activate => {
                ShellRequest::SendTrayCommand(TrayCommand::Activate(key.address))
            }
            TrayItemMessage::Secondary => {
                ShellRequest::SendTrayCommand(TrayCommand::Secondary(key.address))
            }
            TrayItemMessage::FocusWindow(owner) => ShellRequest::FocusAppWindow(AppWindowFocus {
                owner,
                unmatched: TrayMessage::Indicator(KeyedChildEvent {
                    key,
                    event: ChildEvent::Node(TrayItemMessage::Activate),
                }),
            }),
        })
    }

    fn menu_item_clicked(
        &self,
        address: String,
        menu_path: String,
        id: MenuItemId,
    ) -> NodeAction<TrayMessage> {
        let dismissal = self
            .items
            .get()
            .into_iter()
            .flatten()
            .find(|item| item.address == address)
            .map_or(PressDismissal::ClosesMenu, |item| {
                press_dismissal(&item.menu, id)
            });
        let MenuItemId::Dbusmenu(item) = id else {
            return NodeAction::None;
        };
        let command = NodeAction::Shell(ShellRequest::SendTrayCommand(TrayCommand::MenuClick {
            address,
            menu_path,
            id: item,
        }));
        match dismissal {
            PressDismissal::ClosesMenu => {
                NodeAction::Batch(vec![command, NodeAction::Shell(ShellRequest::DismissMenu)])
            }
            PressDismissal::KeepsMenuOpen => command,
        }
    }

    pub fn update(&mut self, message: TrayMessage, clock: Clock) -> NodeAction<TrayMessage> {
        match message {
            TrayMessage::Update(TrayUpdate::Connected(host)) => {
                self.host = TrayHostConnection::Connected(host);
                NodeAction::None
            }
            TrayMessage::Update(TrayUpdate::Items(items)) => {
                self.pixmap_handles = self
                    .pixmap_handles
                    .refreshed(items.iter().flat_map(TrayItem::pixmaps));
                self.reconcile_items(&items);
                self.items.receive(Ok(items), clock);
                NodeAction::None
            }
            TrayMessage::Update(TrayUpdate::HostFailed(failure)) => {
                self.host = TrayHostConnection::Disconnected;
                self.items.receive(Err(failure), clock);
                NodeAction::None
            }
            TrayMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => Self::item_request(key, message),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            TrayMessage::Send { command, token } => self.command(command, token).into(),
            TrayMessage::MenuItemClicked {
                address,
                menu_path,
                id,
            } => self.menu_item_clicked(address, menu_path, id),
            TrayMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<TrayMessage> {
        self.session_bus.subscription(|session_bus| {
            Subscription::run_with(session_bus, status_notifier_tray::updates)
                .map(TrayMessage::Update)
        })
    }
}
