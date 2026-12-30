use iced::{Subscription, Task};
use sottomano_app_integration::browser::firefox::firefox_tabs::FirefoxTabs;
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_styling_model::{HeatLevelBorder, WindowHeat},
    compositor_window_state::CompositorWindowState,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    desktop_windows_apps::terminal_pairing::WindowProcesses,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, panel_menus::agenda_menu::focus_session::FocusSessionConfig};

use super::{
    SessionFocusMessage, SessionFocusState, WarningSnooze,
    daily_totals_gauge::DailyTotalsGauge,
    focus_tracker::{FocusTracker, TrackerMessage},
};

impl SessionFocusState {
    #[must_use]
    pub fn started_at(config: &FocusSessionConfig, clock: Clock) -> Self {
        let tracker = FocusTracker::started_at(clock.utc());
        let daily_totals = DailyTotalsGauge::new(&tracker.ledger.accounted(config), clock.utc());
        Self {
            tracker,
            snooze: WarningSnooze::NotSnoozed,
            daily_totals,
        }
    }

    pub fn track(
        &mut self,
        message: TrackerMessage,
        config: &FocusSessionConfig,
        clock: Clock,
    ) -> Task<SessionFocusMessage> {
        let span_writes = self.tracker.update(message, config, clock.utc());
        self.daily_totals =
            DailyTotalsGauge::new(&self.tracker.ledger.accounted(config), clock.utc());
        Task::future(span_writes).discard()
    }

    pub fn snooze_warning(&mut self, config: &FocusSessionConfig, clock: Clock) {
        self.snooze = WarningSnooze::SnoozedUntil(clock.utc() + config.warning_snooze);
    }

    pub fn idle_subscription(config: &Config) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(
            config.panel_menus.agenda.focus_session.idle_detection_delay,
            FocusTracker::idle_messages,
        )
        .map(SessionFocusMessage::Tracker)
    }

    pub fn load(config: &Config, clock: Clock) -> Task<SessionFocusMessage> {
        Task::perform(
            FocusTracker::load(
                clock.utc(),
                config.panel_menus.agenda.focus_session.history_retention,
            ),
            SessionFocusMessage::Tracker,
        )
    }

    pub fn sleep_subscription(system_bus: &SystemBus) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(system_bus.clone(), FocusTracker::sleep_messages)
            .map(SessionFocusMessage::Tracker)
    }

    pub fn refocus(
        &mut self,
        compositor: &CompositorWindowState,
        processes: &WindowProcesses,
        firefox_tabs: &FirefoxTabs,
    ) -> Task<SessionFocusMessage> {
        self.tracker
            .refocus(compositor, processes, firefox_tabs)
            .map_or_else(Task::none, |probe| {
                Task::perform(probe, SessionFocusMessage::Tracker)
            })
    }

    #[must_use]
    pub fn heat_level_borders(&self, config: &Config) -> Vec<HeatLevelBorder> {
        self.tracker
            .ledger
            .accounted(&config.panel_menus.agenda.focus_session)
            .heat_gradient_steps(&config.theme.palette)
            .into_iter()
            .map(|gradient_step| HeatLevelBorder {
                recent_switches: gradient_step.recent_switches,
                border_color: format!("{:x}", gradient_step.color.to_rgba8()),
            })
            .collect()
    }

    #[must_use]
    pub fn window_heat(&self, window: WindowId, config: &Config, clock: Clock) -> WindowHeat {
        self.tracker
            .ledger
            .accounted(&config.panel_menus.agenda.focus_session)
            .window_heat(window, clock.utc())
    }
}
