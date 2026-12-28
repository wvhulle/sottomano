use iced::{Subscription, Task};
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{
        idle_pause_groups::{IdleChainState, idle_chain_control::IdleChainControl},
        menu_routing::SessionMenuMessage,
        tray_group::tray_items::TrayItems,
    },
};
use sottomano_bottom_start_zone::{
    BottomStartMessage,
    applications_menu::{launch_usage::AppLaunches, menu_routing::ApplicationsMenuMessage},
    settings_menu::{menu_routing::SettingsMenuMessage, shell_settings::ShellSettings},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, KeyedChildEvent, NodeAction, NodeStateMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    window_list::window_sounds::WindowSounds,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    v4l2_camera_holders::CameraHoldersSource, weather::situo_location_fix::LocationUpdateSource,
};
use sottomano_toml_config::Config;
use sottomano_top_center_zone::{
    TopCenterMessage,
    agenda_menu::{
        menu_routing::AgendaMenuMessage,
        notification_group::{NotificationGroupMessage, NotificationIndicatorMessage},
        quiet_schedule_group::{
            QuietScheduleMessage, quiet_schedule_control::QuietScheduleControl,
        },
        session_focus_group::{FocusIndicatorMessage, SessionFocusMessage, SessionFocusState},
    },
};
use sottomano_top_end_zone::{
    TopEndMessage,
    display_menu::{
        dark_mode_group::{DarkModeMessage, dark_mode_control::DarkModeControl},
        menu_routing::DisplayMenuMessage,
    },
    gaming_menu::GamingReadings,
    media_menu::{audio_session::AudioSession, menu_routing::MediaMenuMessage},
};

use super::{menu_routing::PanelMenusMessage, window_menu_bar::WindowMenuBar};
use crate::panel_bars::{bottom_bar::BottomBarMessage, top_bar::TopBarMessage};

pub struct SharedMenuState {
    pub location: LatestSourceValue<LocationUpdateSource>,
    pub shell_settings: ShellSettings,
    pub dark_mode: DarkModeControl,
    pub quiet_schedule: QuietScheduleControl,
    pub session_focus: SessionFocusState,
    pub idle_control: IdleChainControl,
    pub tray: TrayItems,
    pub gaming_readings: GamingReadings,
    pub audio_session: AudioSession,
    pub camera_holders: LatestSourceValue<CameraHoldersSource>,
    pub app_launches: AppLaunches,
    pub window_menu_bar: WindowMenuBar,
}

impl SharedMenuState {
    #[must_use]
    pub fn new(config: &Config, compositor_rules: CompositorRulesFile, clock: Clock) -> Self {
        Self {
            location: LatestSourceValue::default(),
            shell_settings: ShellSettings::from(compositor_rules),
            dark_mode: DarkModeControl::from(clock),
            quiet_schedule: QuietScheduleControl::default(),
            session_focus: SessionFocusState::started_at(
                &config.panel_menus.agenda.focus_session,
                clock,
            ),
            idle_control: IdleChainControl::default(),
            tray: TrayItems::default(),
            gaming_readings: GamingReadings::default(),
            audio_session: AudioSession::default(),
            camera_holders: LatestSourceValue::default(),
            app_launches: AppLaunches::default(),
            window_menu_bar: WindowMenuBar::default(),
        }
    }

    #[must_use]
    pub const fn window_sounds(&self) -> WindowSounds<'_> {
        WindowSounds {
            graph: &self.audio_session.graph,
            camera_holders: &self.camera_holders,
        }
    }

    pub fn load(config: &Config, clock: Clock) -> Task<PanelMenusMessage> {
        Task::batch([
            DarkModeControl::load()
                .map(DisplayMenuMessage::DarkMode)
                .map(PanelMenusMessage::from),
            SessionFocusState::load(config, clock)
                .map(AgendaMenuMessage::SessionFocus)
                .map(PanelMenusMessage::from),
            QuietScheduleControl::load()
                .map(AgendaMenuMessage::QuietSchedule)
                .map(PanelMenusMessage::from),
            WindowMenuBar::load()
                .map(SettingsMenuMessage::WindowMenuBarSwitch)
                .map(PanelMenusMessage::from),
            IdleChainState::load()
                .map(SessionMenuMessage::IdlePause)
                .map(PanelMenusMessage::from),
        ])
    }

    pub fn subscription(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            DarkModeControl::subscription()
                .map(DisplayMenuMessage::DarkMode)
                .map(PanelMenusMessage::from),
            SessionFocusState::idle_subscription(config)
                .map(AgendaMenuMessage::SessionFocus)
                .map(PanelMenusMessage::from),
            self.idle_control
                .subscription(config)
                .map(SessionMenuMessage::IdlePause)
                .map(PanelMenusMessage::from),
            self.tray
                .subscription()
                .map(SessionMenuMessage::Tray)
                .map(PanelMenusMessage::from),
        ])
    }

    pub fn system_bus_subscription(system_bus: &SystemBus) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            source_subscription(LocationUpdateSource {
                system_bus: system_bus.clone(),
            })
            .map(PanelMenusMessage::Location),
            DarkModeControl::resume_subscription(system_bus)
                .map(DisplayMenuMessage::DarkMode)
                .map(PanelMenusMessage::from),
            QuietScheduleControl::resume_subscription(system_bus)
                .map(AgendaMenuMessage::QuietSchedule)
                .map(PanelMenusMessage::from),
            SessionFocusState::sleep_subscription(system_bus)
                .map(AgendaMenuMessage::SessionFocus)
                .map(PanelMenusMessage::from),
        ])
    }

    pub fn update(
        &mut self,
        message: &PanelMenusMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        match message {
            PanelMenusMessage::Location(delivery) => {
                self.location.receive(delivery.clone(), clock);
                self.dark_mode
                    .update(DarkModeMessage::LocationFix(delivery.clone()), clock)
                    .map(DisplayMenuMessage::DarkMode)
                    .map(PanelMenusMessage::from)
            }
            PanelMenusMessage::Bottom(BottomBarMessage::Start(BottomStartMessage::Settings(
                SettingsMenuMessage::WindowMenuBarSwitch(message),
            ))) => self
                .window_menu_bar
                .switch(message)
                .map(SettingsMenuMessage::WindowMenuBarSwitch)
                .map(PanelMenusMessage::from),
            PanelMenusMessage::Bottom(BottomBarMessage::Start(BottomStartMessage::Settings(
                message,
            ))) => self
                .shell_settings
                .update(message.clone())
                .map(PanelMenusMessage::from),
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Display(
                DisplayMenuMessage::DarkMode(message),
            ))) => self
                .dark_mode
                .update(message.clone(), clock)
                .map(DisplayMenuMessage::DarkMode)
                .map(PanelMenusMessage::from),
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Gaming(message))) => {
                self.gaming_readings.receive(message, clock);
                NodeAction::None
            }
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Media(
                MediaMenuMessage::AudioSession(message),
            ))) => {
                self.audio_session.update(message.clone(), config, clock);
                NodeAction::None
            }
            PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Media(
                MediaMenuMessage::CameraHolders(delivery),
            ))) => {
                self.camera_holders.receive(delivery.clone(), clock);
                NodeAction::None
            }
            PanelMenusMessage::Bottom(BottomBarMessage::Start(
                BottomStartMessage::Applications(ApplicationsMenuMessage::CatalogRead(
                    launchable_apps,
                )),
            )) => {
                self.app_launches
                    .launchable_apps
                    .clone_from(launchable_apps);
                NodeAction::None
            }
            PanelMenusMessage::Top(TopBarMessage::Center(TopCenterMessage::Agenda(message))) => {
                self.agenda_changed(message, config, clock)
            }
            PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(
                SessionMenuMessage::IdlePause(message),
            ))) => self
                .idle_control
                .update(message.clone(), clock)
                .map(SessionMenuMessage::IdlePause)
                .map(PanelMenusMessage::from),
            PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(
                SessionMenuMessage::Tray(message),
            ))) => self
                .tray
                .update(message, clock)
                .map(SessionMenuMessage::Tray)
                .map(PanelMenusMessage::from),
            PanelMenusMessage::Shared(shared) => self.shared_change(shared, clock),
            _ => NodeAction::None,
        }
    }

    fn agenda_changed(
        &mut self,
        message: &AgendaMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        let focus_config = &config.panel_menus.agenda.focus_session;
        match message {
            AgendaMenuMessage::QuietSchedule(message) => self
                .quiet_schedule
                .update(message.clone(), clock)
                .map(AgendaMenuMessage::QuietSchedule)
                .map(PanelMenusMessage::from),
            AgendaMenuMessage::Notification(NotificationGroupMessage::Indicator(
                KeyedChildEvent {
                    event: ChildEvent::Node(NotificationIndicatorMessage::DoNotDisturbPressed),
                    ..
                },
            )) => self
                .quiet_schedule
                .update(QuietScheduleMessage::ToggleQuietNow, clock)
                .map(AgendaMenuMessage::QuietSchedule)
                .map(PanelMenusMessage::from),
            AgendaMenuMessage::SessionFocus(SessionFocusMessage::Tracker(message)) => self
                .session_focus
                .track(message.clone(), focus_config, clock)
                .map(AgendaMenuMessage::SessionFocus)
                .map(PanelMenusMessage::from)
                .into(),
            AgendaMenuMessage::SessionFocus(SessionFocusMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(FocusIndicatorMessage::WarningSnoozed),
                ..
            })) => {
                self.session_focus.snooze_warning(focus_config, clock);
                NodeAction::None
            }
            _ => NodeAction::None,
        }
    }

    fn shared_change(
        &mut self,
        shared: &NodeStateMessage,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        if let NodeStateMessage::Focus(focus) = shared {
            self.shell_settings.close_hidden_sliders(focus);
        }
        self.idle_control.shared_change(shared);
        self.tray.session_bus.adopt(shared);
        let dark_mode_change = self
            .dark_mode
            .shared_change(shared, clock)
            .map(DisplayMenuMessage::DarkMode)
            .map(PanelMenusMessage::from);
        let quiet_change = self
            .quiet_schedule
            .shared_change(shared, clock)
            .map(AgendaMenuMessage::QuietSchedule)
            .map(PanelMenusMessage::from);
        NodeAction::Batch(vec![dark_mode_change, quiet_change])
    }
}
