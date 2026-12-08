use iced::{Subscription, Task};
use sottomano_compositor_model::{
    compositor_styling_model::HeatedWindow, compositor_window_facts::WindowTitle,
    compositor_window_state::CompositorWindowState,
};
use sottomano_panel_nodes::group_indicators::node_tree::{NodeAction, PanelNode};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_system_readings::{
    desktop_windows_apps::terminal_emulator_windows::WindowProcesses,
    login_session_presence::focus_time_ledger::FocusSignal,
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use super::{
    SessionFocusGroup, SessionFocusMessage,
    focus_tracker::{FocusTracker, TrackerMessage},
    window_usage::WindowUsage,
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
                let WindowTitle::Titled(title) = &window.title else {
                    return None;
                };
                let color = accounting.switch_heat_color(window.id, &config.theme.palette, now)?;
                HeatedWindow::titled(
                    window.app_id.clone(),
                    title,
                    format!("{:x}", color.to_rgba8()),
                )
            })
            .collect()
    }

    #[must_use]
    pub fn window_usage_hover_card(
        &self,
        window: u64,
        config: &Config,
        clock: Clock,
    ) -> Vec<Section> {
        WindowUsage {
            accounting: self
                .readings
                .tracker
                .ledger
                .accounted(&config.panel_menus.agenda.session_focus),
            window,
        }
        .body(clock.utc())
    }
}
