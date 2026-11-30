use iced::Task;
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::login_session_presence::focus_time_ledger::ScreenEdge;
use sottomano_toml_config::Config;

use super::{
    PanelMenus,
    agenda_menu::{menu_routing::AgendaMenuMessage, quiet_schedule_group::QuietChange},
    menu_routing::PanelMenusMessage,
    menu_update::{MenuUpdate, ShellRequest},
    session_menu::{idle_pause_groups::ScreenOffOverride, menu_routing::SessionMenuMessage},
};

impl PanelMenus {
    pub(super) fn apply_quiet_change(
        &mut self,
        change: QuietChange,
    ) -> MenuUpdate<PanelMenusMessage> {
        match change {
            QuietChange::Unchanged => Task::none().into(),
            QuietChange::ScreenOffAfter(timeout) => {
                self.override_screen_off(ScreenOffOverride::QuietHours(timeout))
            }
            QuietChange::ScreenOffFollowsIdleTimer => {
                self.override_screen_off(ScreenOffOverride::FollowsSlider)
            }
            QuietChange::Ended => self
                .override_screen_off(ScreenOffOverride::FollowsSlider)
                .with_request(ShellRequest::ReleaseHeldToasts),
        }
    }

    fn override_screen_off(
        &mut self,
        screen_off_override: ScreenOffOverride,
    ) -> MenuUpdate<PanelMenusMessage> {
        self.session
            .idle_pause_groups
            .override_screen_off(screen_off_override)
            .map(SessionMenuMessage::IdlePause)
            .map(PanelMenusMessage::Session)
            .into()
    }

    pub(super) fn screen_power_changed(
        &mut self,
        edge: ScreenEdge,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<PanelMenusMessage> {
        self.agenda
            .session_focus_group
            .screen_power_changed(edge, &config.panel_menus.agenda.session_focus, clock)
            .map(AgendaMenuMessage::SessionFocus)
            .map(PanelMenusMessage::Agenda)
            .into()
    }
}
