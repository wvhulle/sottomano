use std::sync::Arc;

use iced::{Subscription, Task};
use situo_location_proxy::LocationUpdate;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    services_menu::menu_routing::ServicesMenuMessage,
    session_menu::{
        SessionMenu, idle_pause_groups::IdlePauseMessage, menu_routing::SessionMenuMessage,
    },
    virtualization_menu::menu_routing::VirtualizationMenuMessage,
};
use sottomano_bottom_start_zone::{
    BottomStartMessage,
    applications_menu::menu_routing::ApplicationsMenuMessage,
    settings_menu::{SettingsMenu, menu_routing::SettingsMenuMessage},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{NodeAction, NodeStateMessage, zone_subscriptions},
    group_menus::group_menu_state::StoredNodeStates,
};
use sottomano_surfaces::background_runtime::{background_work::source_subscription, clock::Clock};
use sottomano_system_readings::{
    Source, system_protocol_clients::dbus_desktop_buses::SystemBus,
    weather::situo_location_fix::LocationUpdateSource,
};
use sottomano_toml_config::Config;
use sottomano_top_center_zone::{
    TopCenterMessage,
    agenda_menu::{
        AgendaMenu,
        menu_routing::AgendaMenuMessage,
        session_focus_group::{FocusSignal, SessionFocusMessage, TrackerMessage},
    },
};
use sottomano_top_end_zone::{
    TopEndMessage,
    display_menu::{
        DisplayMenu, dark_mode_group::DarkModeMessage, menu_routing::DisplayMenuMessage,
    },
    gaming_menu::menu_routing::GamingMenuMessage,
    home_menu::menu_routing::HomeMenuMessage,
    media_menu::menu_routing::MediaMenuMessage,
    session_power_menu::menu_routing::SessionPowerMenuMessage,
};
use sottomano_top_start_zone::{
    TopStartMessage, hardware_menu::menu_routing::HardwareMenuMessage,
    network_menu::menu_routing::NetworkMenuMessage, storage_menu::menu_routing::StorageMenuMessage,
};

use super::{PanelMenus, ShellReadings};

#[derive(Debug, Clone)]
pub enum PanelMenusMessage {
    Location(Result<LocationUpdate, <LocationUpdateSource as Source>::SourceError>),
    TopStart(TopStartMessage),
    TopCenter(TopCenterMessage),
    TopEnd(TopEndMessage),
    BottomStart(BottomStartMessage),
    BottomEnd(BottomEndMessage),
    Shared(NodeStateMessage),
}

impl From<HardwareMenuMessage> for PanelMenusMessage {
    fn from(message: HardwareMenuMessage) -> Self {
        PanelMenusMessage::TopStart(TopStartMessage::Hardware(message))
    }
}

impl From<StorageMenuMessage> for PanelMenusMessage {
    fn from(message: StorageMenuMessage) -> Self {
        PanelMenusMessage::TopStart(TopStartMessage::Storage(message))
    }
}

impl From<NetworkMenuMessage> for PanelMenusMessage {
    fn from(message: NetworkMenuMessage) -> Self {
        PanelMenusMessage::TopStart(TopStartMessage::Network(message))
    }
}

impl From<AgendaMenuMessage> for PanelMenusMessage {
    fn from(message: AgendaMenuMessage) -> Self {
        PanelMenusMessage::TopCenter(TopCenterMessage::Agenda(message))
    }
}

impl From<DisplayMenuMessage> for PanelMenusMessage {
    fn from(message: DisplayMenuMessage) -> Self {
        PanelMenusMessage::TopEnd(TopEndMessage::Display(message))
    }
}

impl From<MediaMenuMessage> for PanelMenusMessage {
    fn from(message: MediaMenuMessage) -> Self {
        PanelMenusMessage::TopEnd(TopEndMessage::Media(message))
    }
}

impl From<GamingMenuMessage> for PanelMenusMessage {
    fn from(message: GamingMenuMessage) -> Self {
        PanelMenusMessage::TopEnd(TopEndMessage::Gaming(message))
    }
}

impl From<HomeMenuMessage> for PanelMenusMessage {
    fn from(message: HomeMenuMessage) -> Self {
        PanelMenusMessage::TopEnd(TopEndMessage::Home(message))
    }
}

impl From<SessionPowerMenuMessage> for PanelMenusMessage {
    fn from(message: SessionPowerMenuMessage) -> Self {
        PanelMenusMessage::TopEnd(TopEndMessage::SessionPower(message))
    }
}

impl From<ApplicationsMenuMessage> for PanelMenusMessage {
    fn from(message: ApplicationsMenuMessage) -> Self {
        PanelMenusMessage::BottomStart(BottomStartMessage::Applications(message))
    }
}

impl From<SettingsMenuMessage> for PanelMenusMessage {
    fn from(message: SettingsMenuMessage) -> Self {
        PanelMenusMessage::BottomStart(BottomStartMessage::Settings(message))
    }
}

impl From<VirtualizationMenuMessage> for PanelMenusMessage {
    fn from(message: VirtualizationMenuMessage) -> Self {
        PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(message))
    }
}

impl From<ServicesMenuMessage> for PanelMenusMessage {
    fn from(message: ServicesMenuMessage) -> Self {
        PanelMenusMessage::BottomEnd(BottomEndMessage::Services(message))
    }
}

impl From<SessionMenuMessage> for PanelMenusMessage {
    fn from(message: SessionMenuMessage) -> Self {
        PanelMenusMessage::BottomEnd(BottomEndMessage::Session(message))
    }
}

impl PanelMenus {
    pub fn update(
        &mut self,
        message: PanelMenusMessage,
        shell_readings: ShellReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        match message {
            PanelMenusMessage::Location(delivery) => {
                let dark_mode_fix = self
                    .top_end
                    .update(
                        TopEndMessage::Display(DisplayMenuMessage::DarkMode(
                            DarkModeMessage::LocationFix(delivery.clone()),
                        )),
                        shell_readings.top_end_state(&self.bottom_end),
                        config,
                        clock,
                    )
                    .map(PanelMenusMessage::TopEnd);
                self.location.receive(delivery, clock);
                NodeAction::Batch(vec![
                    dark_mode_fix,
                    self.top_center
                        .update(
                            TopCenterMessage::Agenda(AgendaMenuMessage::LocationRenewed),
                            shell_readings.agenda_state(&self.location, clock),
                            config,
                            clock,
                        )
                        .map(PanelMenusMessage::TopCenter),
                ])
            }
            PanelMenusMessage::BottomEnd(BottomEndMessage::Session(
                SessionMenuMessage::IdlePause(IdlePauseMessage::ScreenPowerChangedByIdleAction(
                    edge,
                )),
            )) => self
                .top_center
                .update(
                    TopCenterMessage::Agenda(AgendaMenuMessage::SessionFocus(
                        SessionFocusMessage::Tracker(TrackerMessage::Signal(
                            FocusSignal::ScreenPower(edge),
                        )),
                    )),
                    shell_readings.agenda_state(&self.location, clock),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopCenter),
            PanelMenusMessage::TopStart(message) => self
                .top_start
                .update(
                    message,
                    &self.top_end.gaming.readings.gamepad_state.controllers,
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopStart),
            PanelMenusMessage::TopCenter(message) => self
                .top_center
                .update(
                    message,
                    shell_readings.agenda_state(&self.location, clock),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopCenter),
            PanelMenusMessage::TopEnd(message) => self
                .top_end
                .update(
                    message,
                    shell_readings.top_end_state(&self.bottom_end),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopEnd),
            PanelMenusMessage::BottomStart(message) => self
                .bottom_start
                .update(
                    message,
                    shell_readings.bottom_start_state(
                        &self.top_end,
                        self.bottom_start.settings.shell_settings.launcher,
                    ),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::BottomStart),
            PanelMenusMessage::BottomEnd(message) => self
                .bottom_end
                .update(message, shell_readings.session_state(), config, clock)
                .map(PanelMenusMessage::BottomEnd),
            PanelMenusMessage::Shared(shared) => NodeAction::Batch(vec![
                self.top_start
                    .update(
                        TopStartMessage::Shared(shared.clone()),
                        &self.top_end.gaming.readings.gamepad_state.controllers,
                        config,
                        clock,
                    )
                    .map(PanelMenusMessage::TopStart),
                self.top_center
                    .update(
                        TopCenterMessage::Shared(shared.clone()),
                        shell_readings.agenda_state(&self.location, clock),
                        config,
                        clock,
                    )
                    .map(PanelMenusMessage::TopCenter),
                self.top_end
                    .update(
                        TopEndMessage::Shared(shared.clone()),
                        shell_readings.top_end_state(&self.bottom_end),
                        config,
                        clock,
                    )
                    .map(PanelMenusMessage::TopEnd),
                self.bottom_start
                    .update(
                        BottomStartMessage::Shared(shared.clone()),
                        shell_readings.bottom_start_state(
                            &self.top_end,
                            self.bottom_start.settings.shell_settings.launcher,
                        ),
                        config,
                        clock,
                    )
                    .map(PanelMenusMessage::BottomStart),
                self.bottom_end
                    .update(
                        BottomEndMessage::Shared(shared.clone()),
                        shell_readings.session_state(),
                        config,
                        clock,
                    )
                    .map(PanelMenusMessage::BottomEnd),
            ]),
        }
    }

    pub fn subscription<'menus>(
        &'menus self,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            zone_subscriptions(
                &self.top_start,
                &self.top_end.gaming.readings.gamepad_state.controllers,
                config,
            )
            .map(PanelMenusMessage::TopStart),
            zone_subscriptions(
                &self.top_center,
                shell_readings.agenda_state(&self.location, clock),
                config,
            )
            .map(PanelMenusMessage::TopCenter),
            zone_subscriptions(
                &self.top_end,
                shell_readings.top_end_state(&self.bottom_end),
                config,
            )
            .map(PanelMenusMessage::TopEnd),
            zone_subscriptions(
                &self.bottom_start,
                shell_readings.bottom_start_state(
                    &self.top_end,
                    self.bottom_start.settings.shell_settings.launcher,
                ),
                config,
            )
            .map(PanelMenusMessage::BottomStart),
            zone_subscriptions(&self.bottom_end, shell_readings.session_state(), config)
                .map(PanelMenusMessage::BottomEnd),
        ])
    }

    pub fn system_bus_subscription(
        &self,
        system_bus: &SystemBus,
    ) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            source_subscription(LocationUpdateSource {
                system_bus: system_bus.clone(),
            })
            .map(PanelMenusMessage::Location),
            DisplayMenu::bus_subscription(system_bus).map(PanelMenusMessage::from),
            AgendaMenu::bus_subscription(system_bus).map(PanelMenusMessage::from),
        ])
    }

    pub fn load(config: &Config, clock: Clock) -> Task<PanelMenusMessage> {
        Task::batch([
            Task::perform(StoredNodeStates::load(), |stored| {
                PanelMenusMessage::Shared(NodeStateMessage::Restore(Arc::new(stored)))
            }),
            DisplayMenu::load().map(PanelMenusMessage::from),
            SettingsMenu::load().map(PanelMenusMessage::from),
            AgendaMenu::load(config, clock).map(PanelMenusMessage::from),
            SessionMenu::load().map(PanelMenusMessage::from),
        ])
    }
}
