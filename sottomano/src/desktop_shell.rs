use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::Arc,
};

use corredo::theming::text_color;
use iced::{Color, Element, Length, Task, task::Handle, theme::Style, widget::Space, window::Id};
use iced_controller_diagram::ControllerArtwork;
use sottomano_compositor_model::{
    compositor_output_facts, compositor_styling_model::EdgeShadowRendering,
    compositor_window_state::CompositorWindowState,
};
use sottomano_compositors::compositor_connection::CompositorKind;
use sottomano_menus::{
    group_indicators::{group_indicator::HoverFetch, panel_node::NodeAlerts},
    group_menus::group_menu_state::{GroupMenuMessage, OpenGroupMenu},
    panel_menus::app_launcher_menu::AppLauncherMenu,
};
use sottomano_surfaces::{
    background_runtime::{
        clock::Clock,
        load_tally::{WorkKind, WorkMeasurement, record_update, record_view},
    },
    hover_cards::HoverCardHost,
    icon_catalog::{drawable_icon_catalog::IconCatalog, favicons::Favicons},
    notification_toasts::{
        NotificationLayer, NotificationSettings, ToastSurfaceStyle,
        typing_under_cards::{CardBackgroundFade, TypingUnderCards},
    },
    shell_theme::{
        configured_theme::configured_theme, themed_text::point_generic_font_families_at,
    },
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::{
    desktop_windows_apps::{
        desktop_entries::DesktopEntries, desktop_entry_changes,
        terminal_emulator_windows::WindowProcesses, window_edge_placement::Placement,
        workspace_window_snapshot,
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::{Config, ConfigFile, LoadError, SecretPaths, screen_edges::Position};

use crate::{
    compositor_updates::{SwitchHeatEffect, report_missing_compositor, switch_heat_effect},
    desktop_panels::panel_slot_drag::ShellDrag,
    notification_toasts::notification_updates::{AlertRescanNeed, alert_rescan_need},
    panel_contents::PanelContents,
    screen_outputs::{
        edge_backdrops::backdrop_view,
        monitor_surfaces::{Surface, SurfaceRole, query_outputs},
    },
    shell_message::{Message, ShellInteraction},
};

#[derive(Clone)]
pub enum WaylandLink {
    Unconnected,
    Connected(wayland_client::Connection),
}

pub enum DesktopBusLink {
    Disconnected,
    Connected(DesktopBuses),
}

impl DesktopBusLink {
    #[must_use]
    pub fn connected_buses(&self) -> Option<&DesktopBuses> {
        match self {
            Self::Connected(buses) => Some(buses),
            Self::Disconnected => None,
        }
    }
}

pub enum SpringLoad {
    Idle,
    Pending { _abort_on_drop: Handle },
}

pub struct DesktopShell {
    pub wayland: WaylandLink,
    pub desktop_buses: DesktopBusLink,
    pub config_file: ConfigFile,
    pub clock: Clock,
    pub config: Config,
    pub theme: iced::Theme,
    pub panel_contents: PanelContents,
    pub compositor: CompositorWindowState,
    pub window_snapshot: workspace_window_snapshot::Snapshot,
    pub window_placement: Placement,
    pub window_processes: WindowProcesses,
    pub outputs: HashMap<String, compositor_output_facts::OutputInfo>,
    pub surfaces: BTreeMap<Id, Surface>,
    pub backdrops: BTreeMap<Id, Position>,
    pub edge_shadow_rendering: EdgeShadowRendering,
    pub sidebar_widths: HashMap<Id, f32>,
    pub hover_card: HoverCardHost,
    pub active_hover_fetch: HoverFetch,
    pub notifications: NotificationLayer<ShellInteraction>,
    pub desktop_entries: Arc<DesktopEntries>,
    pub icon_catalog: IconCatalog,
    pub favicons: Favicons,
    pub controller_artwork: ControllerArtwork,
    pub pointer_drag: ShellDrag,
    pub typing_under_cards: TypingUnderCards,
    pub spring_load: SpringLoad,
    pub config_home: PathBuf,
    pub workspace_switcher: WorkspaceSwitcher,
}

impl DesktopShell {
    pub fn new(
        wayland: WaylandLink,
        config: Config,
        config_file: ConfigFile,
        secrets: SecretPaths,
        compositor_rules: CompositorRulesFile,
        loaded: Result<Box<Config>, Arc<LoadError>>,
    ) -> (Self, Task<Message>) {
        let _span = tracing::debug_span!("desktop shell init").entered();
        point_generic_font_families_at(&config.theme);
        let clock = Clock::real();
        let config_home = compositor_rules.config_home.clone();
        let shell = Self {
            panel_contents: PanelContents::new(&config, secrets, compositor_rules, clock),
            compositor: CompositorWindowState::default(),
            window_snapshot: workspace_window_snapshot::Snapshot::default(),
            window_placement: Placement::derive(&CompositorWindowState::default()),
            window_processes: WindowProcesses::default(),
            outputs: HashMap::new(),
            surfaces: BTreeMap::new(),
            backdrops: BTreeMap::new(),
            edge_shadow_rendering: CompositorKind::detected().map_or(
                EdgeShadowRendering::SelfDrawnFalloff,
                CompositorKind::edge_shadow_rendering,
            ),
            sidebar_widths: HashMap::new(),
            hover_card: HoverCardHost::default(),
            active_hover_fetch: HoverFetch::NothingToFetch,
            notifications: NotificationLayer::default(),
            desktop_entries: Arc::new(DesktopEntries::default()),
            icon_catalog: IconCatalog::default(),
            favicons: Favicons::default(),
            controller_artwork: ControllerArtwork::decoded(),
            pointer_drag: ShellDrag::Idle,
            typing_under_cards: TypingUnderCards::new(clock.instant, &config.overlay_surfaces),
            spring_load: SpringLoad::Idle,
            config_home,
            workspace_switcher: WorkspaceSwitcher::default(),
            theme: configured_theme(&config.theme.palette),
            wayland,
            desktop_buses: DesktopBusLink::Disconnected,
            config,
            config_file,
            clock,
        };
        let init = Task::batch([
            Task::done(Message::ConfigLoaded(loaded)),
            Task::perform(desktop_entry_changes::load(), Message::DesktopEntriesLoaded),
            AppLauncherMenu::load_launches(clock.utc()).map(Message::TrackerLoaded),
            shell.panel_contents.load(clock),
            NotificationSettings::load().map(Message::from),
            WorkspaceSwitcher::load().map(Message::WorkspaceSwitcher),
            shell.read_configured_workspace_order(),
            report_missing_compositor(),
            query_outputs(),
        ]);
        (shell, init)
    }

    #[must_use]
    pub fn namespace() -> String {
        "sottomano".to_string()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let kind = message_work_kind(&message);
        let _span = tracing::trace_span!("update", kind = %kind).entered();
        let measurement = WorkMeasurement::start();
        let updated = self.measured_update(message);
        record_update(kind, measurement.finish());
        updated
    }

    fn measured_update(&mut self, message: Message) -> Task<Message> {
        self.clock = Clock::real();
        let menu_target_before = self.hover_card.menu.target().cloned();
        let hovered_before = self.hovered_indicator_target();
        let heat_effect = switch_heat_effect(&message);
        let alert_rescan = alert_rescan_need(&message);
        let edge_shadow_shape_before = self.edge_shadow_look().shape;
        let dispatched = self.dispatch_message(message);
        let backdrops_resized = if self.edge_shadow_look().shape == edge_shadow_shape_before {
            Task::none()
        } else {
            self.resize_backdrops()
        };
        self.panel_contents
            .panel_menus
            .agenda
            .session_focus_group
            .refresh_daily_totals(&self.config.panel_menus.agenda.session_focus, self.clock);
        let reheated = if heat_effect == SwitchHeatEffect::Reheats {
            self.panel_contents
                .reheat_switch_heat(&self.config, &self.compositor, self.clock)
        } else {
            Task::none()
        };
        if self.hover_card.menu.target() != menu_target_before.as_ref() {
            let _closed = self
                .panel_contents
                .group_menus
                .update(GroupMenuMessage::Closed);
            self.panel_contents
                .panel_menus
                .session
                .tray_group
                .menu_state
                .close();
            self.panel_contents
                .panel_menus
                .session_power
                .session_power_group
                .menu_state
                .close();
            self.panel_contents.window_menu_bar.menu_state.close();
            self.panel_contents.app_launcher_menu.close_menu();
        }
        let hover_indicators = if self.hovered_indicator_target() == hovered_before {
            Task::none()
        } else {
            self.retarget_hover_indicators()
        };
        let open_menu = self
            .open_group_menu()
            .map(|topic| self.topic_group_menu(topic).open_group_menu());
        let widget_toasts = match alert_rescan {
            AlertRescanNeed::Rescans => self.rescan_group_alerts(open_menu),
            AlertRescanNeed::Skips => {
                self.panel_contents
                    .group_menus
                    .track_open_menu(open_menu, self.clock.instant);
                Task::none()
            }
        };
        let overlay_surfaces = self.reconcile_overlay_surfaces();
        Task::batch([
            dispatched,
            reheated,
            backdrops_resized,
            hover_indicators,
            widget_toasts,
            overlay_surfaces,
        ])
    }

    fn rescan_group_alerts(&mut self, open_menu: Option<OpenGroupMenu>) -> Task<Message> {
        let NodeAlerts {
            toasts: toast_requests,
            panel_raises,
            ..
        } = self.scan_group_alerts();
        self.panel_contents.group_menus.track_source_demand(
            open_menu,
            panel_raises,
            self.clock.instant,
        );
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
            &self.config.overlay_surfaces,
        )
    }

    pub fn view(&self, window: Id) -> Element<'_, Message> {
        let measurement = WorkMeasurement::start();
        let viewed = self.interaction_view(window).map(Message::from);
        record_view(measurement.finish());
        viewed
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
            }) => self.monitor_layout(window, output),
            Some(Surface {
                output,
                role: SurfaceRole::NotificationToasts,
                ..
            }) => Element::from(
                self.notifications.anchored_toasts(
                    output,
                    &self.icon_catalog,
                    &self.config,
                    &self.theme,
                    ToastSurfaceStyle {
                        notification_appearance: self
                            .panel_contents
                            .panel_menus
                            .settings
                            .notification_settings_group
                            .layer
                            .appearance(),
                        panel_appearance: self
                            .panel_contents
                            .panel_menus
                            .settings
                            .panel_settings_group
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
        self.theme.clone()
    }

    #[must_use]
    pub fn style(theme: &iced::Theme) -> Style {
        Style {
            background_color: Color::TRANSPARENT,
            text_color: text_color(theme),
        }
    }
}

fn message_work_kind(message: &Message) -> WorkKind {
    match message {
        Message::Interaction(ShellInteraction::Group(group_interaction)) => WorkKind {
            layer: "GroupInteraction",
            variant: group_interaction.into(),
        },
        Message::Interaction(shell_interaction) => WorkKind {
            layer: "ShellInteraction",
            variant: shell_interaction.into(),
        },
        message => WorkKind {
            layer: "Message",
            variant: message.into(),
        },
    }
}
