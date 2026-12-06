use corredo::popovers::{CascadeDirection, MenuEntry};
use iced::Task;
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, clock::Clock, layer_surfaces::ActivationTokenOutcome,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget},
    icon_catalog::{
        drawable_icon_catalog::{DrawableIconSources, IconCatalog},
        pixmap_handles::PixmapHandles,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::{
    TrayCommand, activate_tray_item, activate_tray_item_with_token,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_windows_apps::{
        status_notifier_tray::{
            self, TrayHost, TrayItem, TrayItemIcon, TrayMenuPath, TrayTooltip, TrayUpdate,
        },
        window_edge_placement::WindowOwner,
    },
    theme_icons::icon_requests::{IconRequest, tray_item_icon_request},
};
use sottomano_toml_config::{Config, element_visibility::ElementVisibility};

use self::tray_item::{TrayItemNode, TrayItemWindow, tray_item_icon};
use crate::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        glyph_headline::GlyphHeadline,
        group_events::GroupEvent,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, NodeKey, PanelNode},
        subscribed_snapshot::SubscribedSnapshot,
    },
    group_menus::menu_node_entries::{
        PressDismissal, menu_icon_side_px, menu_node_entries, menu_node_icon_requests,
        press_dismissal,
    },
    panel_menus::menu_update::{MenuUpdate, ShellRequest},
};

mod tray_item;

use self::tray_item::unidentified_tray_icon_request;

#[derive(Default)]
enum TrayHostConnection {
    #[default]
    Disconnected,
    Connected(TrayHost),
}

#[derive(Default)]
pub struct TrayGroup {
    items: SubscribedSnapshot<Vec<TrayItem>>,
    pixmap_handles: PixmapHandles,
    host: TrayHostConnection,
}

#[derive(Debug, Clone)]
pub enum TrayMessage {
    Update(TrayUpdate),
    Activate(String),
    Secondary(String),
    FocusWindow {
        owner: WindowOwner,
        address: String,
    },
    Send {
        command: TrayCommand,
        token: ActivationTokenOutcome,
    },
    MenuItemClicked {
        address: String,
        menu_path: String,
        id: i32,
    },
}

pub enum Action {
    None,
    Run(Task<TrayMessage>),
    SendWithActivationToken(TrayCommand),
    MenuItemActivated {
        command: TrayCommand,
        dismissal: PressDismissal,
    },
    FocusAppWindow(AppWindowFocus<TrayMessage>),
}

impl From<Action> for MenuUpdate<TrayMessage> {
    fn from(action: Action) -> Self {
        match action {
            Action::None => Task::none().into(),
            Action::Run(task) => task.into(),
            Action::SendWithActivationToken(command) => {
                ShellRequest::SendTrayCommand(command).into()
            }
            Action::MenuItemActivated { command, dismissal } => {
                let menu_click = MenuUpdate::from(ShellRequest::SendTrayCommand(command));
                match dismissal {
                    PressDismissal::ClosesMenu => {
                        menu_click.with_request(ShellRequest::DismissMenu)
                    }
                    PressDismissal::KeepsMenuOpen => menu_click,
                }
            }
            Action::FocusAppWindow(focus) => ShellRequest::FocusAppWindow(focus).into(),
        }
    }
}
impl TrayGroup {
    pub fn subscription() -> iced::Subscription<TrayMessage> {
        iced::Subscription::run(status_notifier_tray::updates).map(TrayMessage::Update)
    }

    #[must_use]
    pub fn icon_requests(&self, config: &Config) -> Vec<IconRequest> {
        let menu_icon_side_px = menu_icon_side_px(config);
        self.items
            .get()
            .into_iter()
            .flatten()
            .flat_map(|item| {
                let item_request = match &item.icon {
                    TrayItemIcon::Named {
                        icon_name,
                        item_theme_path,
                    } => Some(tray_item_icon_request(icon_name, item_theme_path)),
                    TrayItemIcon::NoIcon | TrayItemIcon::Pixmap(_) => None,
                };
                item_request
                    .into_iter()
                    .chain(menu_node_icon_requests(&item.menu, menu_icon_side_px))
            })
            .chain([unidentified_tray_icon_request()])
            .collect()
    }

    pub fn update(&mut self, message: TrayMessage, clock: Clock) -> Action {
        match message {
            TrayMessage::Update(TrayUpdate::Connected(host)) => {
                self.host = TrayHostConnection::Connected(host);
                Action::None
            }
            TrayMessage::Update(TrayUpdate::Items(items)) => {
                self.pixmap_handles = self
                    .pixmap_handles
                    .refreshed(items.iter().flat_map(TrayItem::pixmaps));
                self.items
                    .receive(SnapshotDelivery::live_push(Ok(items)), clock);
                Action::None
            }
            TrayMessage::Update(TrayUpdate::HostFailed(failure)) => {
                self.host = TrayHostConnection::Disconnected;
                self.items
                    .receive(SnapshotDelivery::live_push(Err(failure)), clock);
                Action::None
            }
            TrayMessage::Activate(address) => {
                tracing::debug!("tray {address}: click activates the item");
                Action::SendWithActivationToken(TrayCommand::Activate(address))
            }
            TrayMessage::Secondary(address) => {
                Action::SendWithActivationToken(TrayCommand::Secondary(address))
            }
            TrayMessage::FocusWindow { owner, address } => {
                tracing::debug!("tray {address}: click focuses the window of {owner:?}");
                Action::FocusAppWindow(AppWindowFocus {
                    owner,
                    unmatched: TrayMessage::Activate(address),
                })
            }
            TrayMessage::Send { command, token } => Action::Run(self.command(command, token)),
            TrayMessage::MenuItemClicked {
                address,
                menu_path,
                id,
            } => {
                let dismissal = self
                    .items
                    .get()
                    .into_iter()
                    .flatten()
                    .find(|item| item.address == address)
                    .map_or(PressDismissal::ClosesMenu, |item| {
                        press_dismissal(&item.menu, id)
                    });
                Action::MenuItemActivated {
                    command: TrayCommand::MenuClick {
                        address,
                        menu_path,
                        id,
                    },
                    dismissal,
                }
            }
        }
    }

    fn item_hover_card(item: &TrayItem) -> Vec<Section> {
        vec![match &item.tooltip {
            TrayTooltip::NoTooltip => {
                Section::new("Tooltip", SectionWidget::paragraph(item.name.clone()))
            }
            TrayTooltip::TitleOnly(title) => {
                Section::new("Tooltip", SectionWidget::paragraph(title.clone()))
            }
            TrayTooltip::BodyOnly(body) => {
                Section::new(item.name.clone(), SectionWidget::paragraph(body.clone()))
            }
            TrayTooltip::TitledBody { title, body } => {
                Section::new(title.clone(), SectionWidget::paragraph(body.clone()))
            }
        }]
    }

    #[must_use]
    pub fn menu_entries_named(
        &self,
        item_name: &str,
        config: &Config,
        icon_catalog: &IconCatalog,
        direction: CascadeDirection,
    ) -> Vec<MenuEntry<'static, NodeKey, GroupEvent>> {
        let Some(item) = self
            .items
            .get()
            .into_iter()
            .flatten()
            .find(|item| item.name == item_name)
        else {
            return Vec::new();
        };
        let TrayMenuPath::Exported(menu_path) = item.menu_path.clone() else {
            return Vec::new();
        };
        let item_address = item.address.clone();
        let on_activate = move |id| {
            GroupEvent::from(TrayMessage::MenuItemClicked {
                address: item_address.clone(),
                menu_path: menu_path.clone(),
                id,
            })
        };
        menu_node_entries(
            &item.menu,
            config,
            DrawableIconSources {
                icon_catalog,
                pixmap_handles: &self.pixmap_handles,
            },
            &on_activate,
            direction,
        )
    }

    fn command(&self, command: TrayCommand, token: ActivationTokenOutcome) -> Task<TrayMessage> {
        let TrayHostConnection::Connected(host) = &self.host else {
            return Task::none();
        };
        let host = host.clone();
        match token {
            ActivationTokenOutcome::Issued(activation_token) => logged_failure_task(
                "tray: activate".to_owned(),
                activate_tray_item_with_token(host, command, activation_token),
            ),
            ActivationTokenOutcome::Unavailable => logged_failure_task(
                "tray: activate".to_owned(),
                activate_tray_item(host, command),
            ),
        }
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
}

#[derive(Clone, Copy)]
pub struct TrayPanel<'model, WindowMatches> {
    pub tray: &'model TrayGroup,
    pub icon_catalog: &'model IconCatalog,
    pub window_matches: WindowMatches,
}

impl<'model, WindowMatches> PanelNode<'model> for TrayPanel<'model, WindowMatches>
where
    WindowMatches: Fn(&WindowOwner) -> bool + Copy + 'model,
{
    type Message = TrayMessage;
    type Interaction = TrayMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Tray.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::DotsThreeVertical(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let tray = self.tray;
        let icon_sources = DrawableIconSources {
            icon_catalog: self.icon_catalog,
            pixmap_handles: &tray.pixmap_handles,
        };
        tray.visible(config)
            .into_iter()
            .map(|item| {
                let item_rule = config.panel_menus.session.tray.rule(&item.id);
                ErasedIndicator(TrayItemNode {
                    tray,
                    item,
                    icon: tray_item_icon(icon_sources, &item.icon),
                    window: TrayItemWindow::resolve(&item_rule, item, &self.window_matches),
                    left_click: item_rule.left_click,
                    middle_click: item_rule.middle_click,
                    right_click: item_rule.right_click,
                })
                .into()
            })
            .collect()
    }
}

impl<'model, WindowMatches> IndicatorGroup<'model> for TrayPanel<'model, WindowMatches>
where
    WindowMatches: Fn(&WindowOwner) -> bool + Copy + 'model,
{
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tray)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::Tray.title()),
            status: StatusLook::default(),
        })
    }
}
