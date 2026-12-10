use iced::{Subscription, Task};
use sottomano_app_integration::terminal::WindowProcesses;
use sottomano_compositor_model::{
    compositor_styling_model::HeatedWindow, compositor_window_state::CompositorWindowState,
};
use sottomano_panel_nodes::group_indicators::node_tree::{NodeAction, PanelNode};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    login_session_presence::focus_time_ledger::FocusSignal,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use super::{
    SessionFocusGroup, SessionFocusMessage,
    focus_tracker::{FocusTracker, TrackerMessage},
};

impl SessionFocusGroup {
    pub fn load(clock: Clock) -> Task<SessionFocusMessage> {
        Task::perform(
            FocusTracker::load(clock.utc()),
            SessionFocusMessage::Tracker,
        )
    }

    pub fn sleep_subscription(buses: &DesktopBuses) -> Subscription<SessionFocusMessage> {
        Subscription::run_with(buses.clone(), FocusTracker::sleep_messages)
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
        self.readings.shown_titles.observe(compositor);
        self.readings
            .tracker
            .refocus(compositor, processes)
            .map_or_else(Task::none, |probe| {
                Task::perform(probe, SessionFocusMessage::Tracker)
            })
    }

    #[must_use]
    pub fn heated_windows(
        &self,
        compositor: &CompositorWindowState,
        config: &Config,
        clock: Clock,
    ) -> Vec<HeatedWindow> {
        let accounting = self
            .readings
            .tracker
            .ledger
            .accounted(&config.panel_menus.agenda.session_focus);
        let now = clock.utc();
        let mut windows: Vec<_> = compositor.windows.values().collect();
        windows.sort_by_key(|window| window.id);
        windows
            .into_iter()
            .filter_map(|window| {
                let shown_titles = self
                    .readings
                    .shown_titles
                    .titles_by_window
                    .get(&window.id)?;
                let color = accounting.switch_heat_color(window.id, &config.theme.palette, now)?;
                let border_color = format!("{:x}", color.to_rgba8());
                Some(shown_titles.iter().filter_map(move |shown_title| {
                    HeatedWindow::titled(window.app_id.clone(), shown_title, border_color.clone())
                }))
            })
            .flatten()
            .collect()
    }
}
