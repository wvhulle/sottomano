use iced::{Subscription, Task};
use sottomano_compositor_model::{
    compositor_ids::WindowId,
    compositor_styling_model::{HeatLevelBorder, WindowHeat},
    compositor_window_state::CompositorWindowState,
};
use sottomano_panel_nodes::group_indicators::node_tree::{NodeAction, PanelNode};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    desktop_windows_apps::terminal_pairing::WindowProcesses,
    login_session_presence::focus_time_ledger::FocusSignal,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use super::{
    SessionFocusGroup, SessionFocusMessage,
    focus_tracker::{FocusTracker, TrackerMessage},
};

impl SessionFocusGroup {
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

    pub fn record_signal(
        &mut self,
        signal: FocusSignal,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SessionFocusMessage> {
        self.update(
            SessionFocusMessage::Tracker(TrackerMessage::Signal(signal)),
            config,
            clock,
            (),
        )
    }

    pub fn refocus(
        &mut self,
        compositor: &CompositorWindowState,
        processes: &WindowProcesses,
    ) -> Task<SessionFocusMessage> {
        self.focus_state
            .tracker
            .refocus(compositor, processes)
            .map_or_else(Task::none, |probe| {
                Task::perform(probe, SessionFocusMessage::Tracker)
            })
    }

    #[must_use]
    pub fn heat_level_borders(&self, config: &Config) -> Vec<HeatLevelBorder> {
        self.focus_state
            .tracker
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
        self.focus_state
            .tracker
            .ledger
            .accounted(&config.panel_menus.agenda.focus_session)
            .window_heat(window, clock.utc())
    }
}
