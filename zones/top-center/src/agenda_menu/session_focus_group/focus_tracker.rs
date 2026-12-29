use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use iced::futures::{Stream, StreamExt, stream};
use sottomano_app_integration::browser::firefox::firefox_tabs::FirefoxTabs;
use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_system_readings::{
    blocking_background_work::blocking,
    desktop_windows_apps::terminal_pairing::WindowProcesses,
    login_session_presence::{
        focus_time_ledger::{FocusIdentity, FocusLedger, FocusSignal, LoadedSpans},
        logind_manager,
        wayland_idle_notify::input_idle_edges,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::panel_menus::agenda_menu::focus_session::FocusSessionConfig;

use crate::agenda_menu::session_focus_group::sqlite_focus_spans;

const LOADED_HISTORY: TimeDelta = TimeDelta::days(1);

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProbedWindowFocus {
    FocusedWindowIdentity(FocusIdentity),
    NoWindowFocused,
}

pub struct FocusTracker {
    pub ledger: FocusLedger,
    last_probed_window_focus: ProbedWindowFocus,
}

#[derive(Debug, Clone)]
pub enum TrackerMessage {
    Loaded(LoadedSpans),
    Signal(FocusSignal),
}

impl FocusTracker {
    #[must_use]
    pub fn started_at(now: DateTime<Utc>) -> Self {
        Self {
            ledger: FocusLedger::started_at(now),
            last_probed_window_focus: ProbedWindowFocus::NoWindowFocused,
        }
    }

    pub async fn load(now: DateTime<Utc>, history_retention: TimeDelta) -> TrackerMessage {
        TrackerMessage::Loaded(
            sqlite_focus_spans::load_since(now - LOADED_HISTORY, now - history_retention).await,
        )
    }

    pub fn idle_messages(
        idle_detection_delay: &Duration,
    ) -> impl Stream<Item = TrackerMessage> + Send + use<> {
        input_idle_edges(*idle_detection_delay)
            .map(|edge| TrackerMessage::Signal(FocusSignal::Idle(edge)))
    }

    pub fn sleep_messages(
        system_bus: &SystemBus,
    ) -> impl Stream<Item = TrackerMessage> + Send + use<> {
        logind_manager::sleep_edges(system_bus)
            .map(|edge| TrackerMessage::Signal(FocusSignal::Sleep(edge)))
    }

    pub fn refocus(
        &mut self,
        compositor: &CompositorWindowState,
        processes: &WindowProcesses,
        firefox_tabs: &FirefoxTabs,
    ) -> Option<impl Future<Output = TrackerMessage> + Send + use<>> {
        let probed = FocusIdentity::focused_window_identity(compositor, processes, firefox_tabs)
            .map_or(
                ProbedWindowFocus::NoWindowFocused,
                ProbedWindowFocus::FocusedWindowIdentity,
            );
        if probed == self.last_probed_window_focus {
            return None;
        }
        self.last_probed_window_focus = probed.clone();
        Some(async move {
            TrackerMessage::Signal(match probed {
                ProbedWindowFocus::FocusedWindowIdentity(identity) => {
                    blocking("focus probe", move || {
                        FocusSignal::WindowFocused(identity.probed())
                    })
                    .await
                }
                ProbedWindowFocus::NoWindowFocused => FocusSignal::NoWindowFocused,
            })
        })
    }

    pub fn update(
        &mut self,
        message: TrackerMessage,
        config: &FocusSessionConfig,
        now: DateTime<Utc>,
    ) -> impl Future<Output = ()> + Send + use<> {
        let span_writes = match message {
            TrackerMessage::Loaded(loaded) => {
                self.ledger.load_history(loaded, config);
                Vec::new()
            }
            TrackerMessage::Signal(signal) => {
                let span_writes = self.ledger.fold(signal, now, config);
                self.ledger.forget_ended_before(now - LOADED_HISTORY);
                span_writes
            }
        };
        stream::iter(span_writes).for_each(sqlite_focus_spans::record)
    }
}
