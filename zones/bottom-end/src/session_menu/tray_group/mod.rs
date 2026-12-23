use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_system_readings::{
    desktop_windows_apps::{
        application_menu_nodes::MenuItemId, status_notifier_tray::TrayItemsSource,
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
mod tray_host_commands;
mod tray_item;

use std::collections::BTreeMap;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::Row};
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        indicator_controls::IndicatorPinning,
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelItem, PanelNode, PinState, RestoredStates,
        },
        row_selection::RowSelection,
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
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    icon_catalog::{
        drawable_icon_catalog::{DrawableIconSources, IconCatalog},
        pixmap_handles::PixmapHandles,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;
use sottomano_system_readings::desktop_windows_apps::{
    status_notifier_tray::{self, TrayHost, TrayItem, TrayUpdate},
    window_edge_placement::Placement,
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};

use self::tray_item::{TrayItemMessage, TrayItemRow, TrayRowFromParent};

pub enum TrayHostConnection {
    Disconnected,
    Connected(TrayHost),
}

#[derive(Clone, Copy)]
pub struct TrayFromParent<'parent> {
    pub icon_catalog: &'parent IconCatalog,
    pub window_placement: &'parent Placement,
}

pub struct TrayGroup {
    pub items: LatestSourceValue<TrayItemsSource>,
    pub pixmap_handles: PixmapHandles,
    pub host: TrayHostConnection,
    pub rows: BTreeMap<String, TrayItemRow>,
    pub stored: RestoredStates,
    pub session_bus: BusLink<SessionBus>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum TrayMessage {
    Update(TrayUpdate),
    Item(String, TrayItemMessage),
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

impl From<NodeStateMessage> for TrayMessage {
    fn from(message: NodeStateMessage) -> Self {
        TrayMessage::State(message)
    }
}

impl Default for TrayGroup {
    fn default() -> Self {
        Self {
            items: LatestSourceValue::default(),
            pixmap_handles: PixmapHandles::default(),
            host: TrayHostConnection::Disconnected,
            rows: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
            session_bus: BusLink::Connecting,
            state: GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tray)),
        }
    }
}

impl TrayGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Tray.title())
    }

    #[must_use]
    pub fn visible<'group>(&'group self, config: &Config) -> Vec<&'group TrayItem> {
        self.items
            .get()
            .into_iter()
            .flatten()
            .filter(|item| {
                config.panel_menus.session.tray.rule(&item.id).icon == ElementVisibility::Shown
            })
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: TrayFromParent<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, TrayMessage>> {
        self.placed_rows(
            config,
            clock,
            input,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: TrayFromParent<'node>,
        placement: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, TrayMessage>) -> Placed,
    ) -> Vec<Placed> {
        let icon_sources = DrawableIconSources {
            icon_catalog: input.icon_catalog,
            pixmap_handles: &self.pixmap_handles,
        };
        self.visible(config)
            .into_iter()
            .filter_map(|item| {
                let row = self.rows.get(&item.address)?;
                let address = item.address.clone();
                selection
                    .admits(row.state.effective_pin(&self.state))
                    .then(|| {
                        placed(
                            &row.state,
                            row.view(
                                config,
                                clock,
                                placement,
                                TrayRowFromParent {
                                    item,
                                    items: &self.items,
                                    icon_sources,
                                    window_placement: input.window_placement,
                                },
                                &self.state,
                            )
                            .map(move |message| TrayMessage::Item(address.clone(), message)),
                        )
                    })
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        input: TrayFromParent<'_>,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let item = self
            .items
            .get()
            .into_iter()
            .flatten()
            .find(|item| TrayItemRow::item_row_name(item) == *row)?;
        let item_row = self.rows.get(&item.address)?;
        Some(item_row.hover_card(
            config,
            clock,
            TrayRowFromParent {
                item,
                items: &self.items,
                icon_sources: DrawableIconSources {
                    icon_catalog: input.icon_catalog,
                    pixmap_handles: &self.pixmap_handles,
                },
                window_placement: input.window_placement,
            },
            &self.state,
        ))
    }

    fn reconcile_rows(&mut self, items: &[TrayItem]) {
        self.rows
            .retain(|address, _| items.iter().any(|item| item.address == *address));
        let added_items: Vec<&TrayItem> = items
            .iter()
            .filter(|item| !self.rows.contains_key(&item.address))
            .collect();
        added_items.into_iter().for_each(|item| {
            let mut state = IndicatorState {
                pinning: IndicatorPinning::Unpinnable,
                ..IndicatorState::from(self.state.row_key(&TrayItemRow::item_row_name(item)))
            };
            self.stored.prepare(&mut state);
            self.rows
                .insert(item.address.clone(), TrayItemRow { state });
        });
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TrayMessage> {
        NodeAction::Batch(
            self.rows
                .iter_mut()
                .map(|(address, row)| {
                    let address = address.clone();
                    row.update(
                        TrayItemMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(move |message| TrayMessage::Item(address.clone(), message))
                })
                .collect(),
        )
    }

    fn item_request(address: &str, message: &TrayItemMessage) -> NodeAction<TrayMessage> {
        match message {
            TrayItemMessage::Activate => NodeAction::Shell(ShellRequest::SendTrayCommand(
                TrayCommand::Activate(address.to_owned()),
            )),
            TrayItemMessage::Secondary => NodeAction::Shell(ShellRequest::SendTrayCommand(
                TrayCommand::Secondary(address.to_owned()),
            )),
            TrayItemMessage::FocusWindow(owner) => {
                NodeAction::Shell(ShellRequest::FocusAppWindow(AppWindowFocus {
                    owner: owner.clone(),
                    unmatched: TrayMessage::Item(address.to_owned(), TrayItemMessage::Activate),
                }))
            }
            TrayItemMessage::State(_) => NodeAction::None,
        }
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
}

impl PanelNode for TrayGroup {
    type Message = TrayMessage;
    type FromParent<'parent> = TrayFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TrayMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, TrayMessage> {
            IconGlyph::from(Phosphor::DotsThreeVertical(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(icon_view(config)).group_view(&self.state, config));
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    from_parent,
                    DrawPlacement::PanelItem,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: TrayMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TrayMessage> {
        match message {
            TrayMessage::Update(TrayUpdate::Connected(host)) => {
                self.host = TrayHostConnection::Connected(host);
                NodeAction::None
            }
            TrayMessage::Update(TrayUpdate::Items(items)) => {
                self.pixmap_handles = self
                    .pixmap_handles
                    .refreshed(items.iter().flat_map(TrayItem::pixmaps));
                self.reconcile_rows(&items);
                self.items.receive_pushed(Ok(Arc::new(items)));
                NodeAction::None
            }
            TrayMessage::Update(TrayUpdate::HostFailed(failure)) => {
                self.host = TrayHostConnection::Disconnected;
                self.items.receive_pushed(Err(failure));
                NodeAction::None
            }
            TrayMessage::Item(address, message) => {
                let request = TrayGroup::item_request(&address, &message);
                let Some(row) = self.rows.get_mut(&address) else {
                    return request;
                };
                let updated = row
                    .update(message, config, clock, &self.state)
                    .map(move |message| TrayMessage::Item(address.clone(), message));
                NodeAction::Batch(vec![request, updated])
            }
            TrayMessage::Send { command, token } => self.command(command, token).into(),
            TrayMessage::MenuItemClicked {
                address,
                menu_path,
                id,
            } => self.menu_item_clicked(address, menu_path, id),
            TrayMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                self.stored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            TrayMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<TrayMessage> {
        self.session_bus.subscription(|session_bus| {
            Subscription::run_with(session_bus, status_notifier_tray::updates)
                .map(TrayMessage::Update)
        })
    }
}
