use std::{
    collections::{BTreeMap, HashMap},
    env,
    path::PathBuf,
    sync::Arc,
};

use corredo::{
    popovers::{IconColumn, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Color, Element, Length, Task,
    task::Handle,
    theme::Style,
    widget::{Space, mouse_area},
    window::Id,
};
use sottomano_app_integration::{
    browser::firefox::firefox_tabs::FirefoxTabs, shell_integration::shell_label::ShellReports,
};
use sottomano_compositor_model::{
    compositor_backend::CompositorBackend,
    compositor_output_facts,
    compositor_styling_model::{CompositorStylingFacts, EdgeShadowRendering},
    compositor_window_state::CompositorWindowState,
};
use sottomano_panel_menus::panel_menus::{
    menu_routing::PanelMenusMessage, panel_alerts::PanelAlerts,
};
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMenu,
    group_indicators::node_tree::{BusLink, NodeStateMessage},
    group_menus::group_menu_state::{GroupMenuMessage, GroupMenuOpening, OpenGroupMenu},
};
use sottomano_shell_themes::palette_theme::palette_theme;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::HoverCardHost,
    icon_catalog::{drawable_icon_catalog::IconCatalog, favicons::Favicons},
    notification_toasts::{
        NotificationLayer, NotificationSettings, ToastSurfaceStyle,
        typing_under_cards::{CardBackgroundFade, TypingUnderCards},
    },
    shell_theme::themed_text::point_generic_font_families_at,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::{
    desktop_windows_apps::{
        desktop_entries::DesktopEntries,
        desktop_entry_changes,
        terminal_pairing::{WindowProcesses, pairing_worker_runs::WindowPairing},
        window_edge_placement::Placement,
        workspace_window_snapshot,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::{
    Config, ConfigFile, LoadError, SecretPaths,
    screen_edges::{PerEdge, Position},
};

use crate::{
    appearance_control_link::AppearanceStatusLink,
    compositor_updates::{
        SwitchHeatEffect, followed_compositor_events, probed_modifier_bind_support,
        probed_window_tagging, reported_compositor_version, switch_heat_effect,
    },
    desktop_panels::panel_slot_drag::ShellDrag,
    notification_toasts::notification_updates::{AlertRescanNeed, alert_rescan_need},
    panel_contents::PanelContents,
    quiet_control_link::QuietStatusLink,
    screen_outputs::{
        edge_backdrops::backdrop_view,
        edge_reveal::EdgePointer,
        monitor_surfaces::{Surface, SurfaceRole, query_outputs},
    },
    shell_message::{Message, ShellInteraction},
};

#[derive(Clone)]
pub enum WaylandLink {
    Unconnected,
    Connected(wayland_client::Connection),
}

pub enum SpringLoad {
    Idle,
    Pending { _abort_on_drop: Handle },
}

pub struct DesktopShell<Backend> {
    pub compositor_backend: Backend,
    pub wayland: WaylandLink,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub(crate) quiet_status_link: QuietStatusLink,
    pub(crate) appearance_status_link: AppearanceStatusLink,
    pub config_file: ConfigFile,
    pub clock: Clock,
    pub config: Config,
    pub panel_contents: PanelContents,
    pub compositor: CompositorWindowState,
    pub window_snapshot: workspace_window_snapshot::Snapshot,
    pub window_placement: Placement,
    pub window_processes: WindowProcesses,
    pub window_pairing: WindowPairing,
    pub shell_reports: ShellReports,
    pub firefox_tabs: FirefoxTabs,
    pub outputs: HashMap<String, compositor_output_facts::OutputInfo>,
    pub surfaces: BTreeMap<Id, Surface>,
    pub backdrops: BTreeMap<Id, Position>,
    pub edge_shadow_rendering: EdgeShadowRendering,
    pub sidebar_widths: HashMap<Id, f32>,
    pub edge_pointers: BTreeMap<Id, PerEdge<EdgePointer>>,
    pub hover_card: HoverCardHost,
    pub notifications: NotificationLayer<ShellInteraction>,
    pub desktop_entries: Arc<DesktopEntries>,
    pub icon_catalog: IconCatalog,
    pub favicons: Favicons,
    pub pointer_drag: ShellDrag,
    pub typing_under_cards: TypingUnderCards,
    pub spring_load: SpringLoad,
    pub config_home: PathBuf,
    pub workspace_switcher: WorkspaceSwitcher,
    pub(crate) panel_alerts: PanelAlerts,
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub fn new(
        wayland: WaylandLink,
        config: Config,
        config_file: ConfigFile,
        secrets: SecretPaths,
        config_home: PathBuf,
        compositor_backend: Backend,
        loaded: Result<Box<Config>, Arc<LoadError>>,
    ) -> (Self, Task<Message>) {
        let _span = tracing::debug_span!("desktop shell init").entered();
        point_generic_font_families_at(&config.theme);
        let clock = Clock::real();
        let compositor_rules = CompositorRulesFile::new(
            &config_home,
            CompositorStylingFacts::from(&compositor_backend),
        );
        let shell = Self {
            panel_contents: PanelContents::new(&config, secrets, compositor_rules, clock),
            compositor: CompositorWindowState::default(),
            window_snapshot: workspace_window_snapshot::Snapshot::default(),
            window_placement: Placement::derive(&CompositorWindowState::default()),
            window_processes: WindowProcesses::default(),
            window_pairing: WindowPairing::from(&config.window_list.agents),
            shell_reports: ShellReports {
                home: env::home_dir().unwrap_or_default(),
                ..ShellReports::default()
            },
            firefox_tabs: FirefoxTabs::default(),
            panel_alerts: PanelAlerts::default(),
            outputs: HashMap::new(),
            surfaces: BTreeMap::new(),
            backdrops: BTreeMap::new(),
            edge_shadow_rendering: compositor_backend.edge_shadow_rendering(),
            sidebar_widths: HashMap::new(),
            edge_pointers: BTreeMap::new(),
            hover_card: HoverCardHost::default(),
            notifications: NotificationLayer::default(),
            desktop_entries: Arc::new(DesktopEntries::default()),
            icon_catalog: IconCatalog::default(),
            favicons: Favicons::default(),
            pointer_drag: ShellDrag::Idle,
            typing_under_cards: TypingUnderCards::new(
                clock.instant,
                config.theme.transition_duration,
            ),
            spring_load: SpringLoad::Idle,
            config_home,
            workspace_switcher: WorkspaceSwitcher::default(),
            wayland,
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            quiet_status_link: QuietStatusLink::Unpublished,
            appearance_status_link: AppearanceStatusLink::Unpublished,
            config,
            config_file,
            clock,
            compositor_backend,
        };
        let init = Task::batch([
            Task::done(Message::ConfigLoaded(loaded)),
            Task::perform(desktop_entry_changes::load(), Message::DesktopEntriesLoaded),
            AppLauncherMenu::load_launches(clock.utc()).map(Message::TrackerLoaded),
            shell.panel_contents.load(&shell.config, clock),
            NotificationSettings::load().map(Message::from),
            WorkspaceSwitcher::load().map(Message::WorkspaceSwitcher),
            shell.read_configured_workspace_order(),
            followed_compositor_events(&shell.compositor_backend),
            probed_window_tagging(&shell.compositor_backend),
            probed_modifier_bind_support(&shell.compositor_backend),
            reported_compositor_version(&shell.compositor_backend),
            query_outputs(&shell.compositor_backend),
        ]);
        (shell, init)
    }

    #[must_use]
    pub fn namespace() -> String {
        "sottomano".to_string()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let _span = tracing::trace_span!("update").entered();
        self.applied_update(message)
    }

    fn applied_update(&mut self, message: Message) -> Task<Message> {
        self.clock = Clock::real();
        let menu_target_before = self.hover_card.menu.target().cloned();
        let hovered_before = self.hovered_indicator_target();
        let focus_before = self.menu_focus();
        let heat_effect = switch_heat_effect(&message);
        let alert_rescan = alert_rescan_need(&message);
        let edge_shadow_shape_before = self.edge_shadow_look().shape;
        let edge_layers_before = self.edge_layer_behaviours();
        let dispatched = self.dispatch_message(message);
        let edges_reserved = if self.edge_layer_behaviours() == edge_layers_before {
            Task::none()
        } else {
            self.reserve()
        };
        let backdrops_resized = if self.edge_shadow_look().shape == edge_shadow_shape_before {
            Task::none()
        } else {
            self.resize_backdrops()
        };
        let reheated = if heat_effect == SwitchHeatEffect::Reheats {
            let reheat_action =
                self.panel_contents
                    .reheat_switch_heat(&self.config, &self.compositor, self.clock);
            self.apply_node_action(reheat_action)
        } else {
            Task::none()
        };
        if self.hover_card.menu.target() != menu_target_before.as_ref() {
            let _closed = self.panel_contents.group_menus.update(
                GroupMenuMessage::Closed,
                &self.config,
                self.clock,
            );
            self.panel_contents.app_launcher_menu.forget_inspected_app();
        }
        let hover_indicators = if self.hovered_indicator_target() == hovered_before {
            Task::none()
        } else {
            self.retarget_hover_indicators()
        };
        let opening = self
            .open_group_menu()
            .map_or(GroupMenuOpening::Closed, |topic| {
                GroupMenuOpening::Open(OpenGroupMenu {
                    topic,
                    families: self
                        .topic_cascade_groups(topic, MenuRowLayout::in_panel(IconColumn::Reserved))
                        .iter()
                        .map(|group| group.identity.family)
                        .collect(),
                })
            });
        let widget_toasts = match alert_rescan {
            AlertRescanNeed::Rescans => self.rescan_group_alerts(opening),
            AlertRescanNeed::Skips => {
                self.panel_contents
                    .group_menus
                    .track_open_menu(opening, self.clock.instant);
                Task::none()
            }
        };
        let overlay_surfaces = self.reconcile_overlay_surfaces();
        let requested_icons = self.request_icons();
        let focus = self.menu_focus();
        let refocused = if focus == focus_before {
            Task::none()
        } else {
            self.update_panel_menus(PanelMenusMessage::Shared(NodeStateMessage::Focus(focus)))
        };
        Task::batch([
            refocused,
            dispatched,
            reheated,
            backdrops_resized,
            edges_reserved,
            hover_indicators,
            widget_toasts,
            overlay_surfaces,
            requested_icons,
        ])
    }

    fn rescan_group_alerts(&mut self, opening: GroupMenuOpening) -> Task<Message> {
        let toast_requests = self.panel_alerts.toasts();
        self.panel_contents
            .group_menus
            .track_open_menu(opening, self.clock.instant);
        self.notifications
            .show_widget_toasts(
                toast_requests,
                &self.window_placement,
                &self.window_processes,
                &self.config,
                self.clock,
            )
            .map(Message::from)
    }

    fn toast_background_fade(&self, output: &str) -> CardBackgroundFade {
        self.typing_under_cards.background_fade_on(
            output,
            &self.compositor,
            self.clock.instant,
            &self.config.notification_toasts.while_typing,
        )
    }

    pub fn view(&self, window: Id) -> Element<'_, Message> {
        self.interaction_view(window).map(Message::from)
    }

    fn interaction_view(&self, window: Id) -> Element<'_, ShellInteraction> {
        let _span = tracing::trace_span!("view", ?window).entered();
        let blank = || Space::new().width(Length::Fill).height(Length::Fill);
        if let Some(&position) = self.backdrops.get(&window) {
            return backdrop_view(
                self.edge_shadow_rendering,
                position,
                self.edge_shadow_look(),
            );
        }
        match self.surfaces.get(&window) {
            Some(Surface {
                output,
                role: SurfaceRole::Panel,
                ..
            }) => mouse_area(self.monitor_layout(window, output))
                .on_exit(ShellInteraction::PointerLeftSurface)
                .into(),
            Some(Surface {
                output,
                role: SurfaceRole::NotificationToasts,
                ..
            }) => Element::from(
                self.notifications.anchored_toasts(
                    output,
                    &self.icon_catalog,
                    &self.config,
                    *palette_theme(&self.config.theme.palette).extended_palette(),
                    ToastSurfaceStyle {
                        notification_appearance: self
                            .panel_contents
                            .panel_menus
                            .bottom_start
                            .settings
                            .notification_popups_group
                            .layer
                            .appearance(),
                        panel_appearance: self
                            .panel_contents
                            .panel_menus
                            .bottom_start
                            .settings
                            .panels_group
                            .layer
                            .appearance(),
                        panel_clearance: self.panel_clearance(output),
                        background_fade: self.toast_background_fade(output),
                    },
                    self.clock,
                ),
            )
            .map(ShellInteraction::Notification),
            _ => blank().into(),
        }
    }

    #[must_use]
    pub fn theme(&self, _window: Id) -> iced::Theme {
        palette_theme(&self.config.theme.palette)
    }

    #[must_use]
    pub fn style(theme: &iced::Theme) -> Style {
        Style {
            background_color: Color::TRANSPARENT,
            text_color: text_color(theme),
        }
    }
}
