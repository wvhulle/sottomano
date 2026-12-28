use std::sync::Arc;

use iced::{Subscription, Task};
use situo_location_proxy::LocationUpdate;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    services_menu::menu_routing::ServicesMenuMessage,
    session_menu::{idle_pause_groups::IdlePauseMessage, menu_routing::SessionMenuMessage},
    virtualization_menu::menu_routing::VirtualizationMenuMessage,
};
use sottomano_bottom_start_zone::{
    BottomStartMessage, applications_menu::menu_routing::ApplicationsMenuMessage,
    settings_menu::menu_routing::SettingsMenuMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{NodeAction, NodeStateMessage, PanelNode},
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
        location_group::LocationMessage,
        menu_routing::AgendaMenuMessage,
        session_focus_group::{FocusSignal, SessionFocusMessage, TrackerMessage},
        weather_group::WeatherMessage,
    },
};
use sottomano_top_end_zone::{
    TopEndMessage, TopEndParentState,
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
                        config,
                        clock,
                        TopEndParentState {
                            idle_chain: self
                                .bottom_end
                                .session
                                .idle_pause_groups
                                .chain_state
                                .idle_chain(),
                            desktop_entries: shell_readings.desktop_entries,
                            outputs: shell_readings.outputs,
                            icon_catalog: shell_readings.icon_catalog,
                        },
                    )
                    .map(PanelMenusMessage::TopEnd);
                self.location.receive(delivery, clock);
                NodeAction::Batch(vec![
                    dark_mode_fix,
                    self.top_center
                        .update(
                            TopCenterMessage::Agenda(AgendaMenuMessage::Location(
                                LocationMessage::LocationRenewed,
                            )),
                            config,
                            clock,
                            &self.location,
                        )
                        .map(PanelMenusMessage::TopCenter),
                    self.top_center
                        .update(
                            TopCenterMessage::Agenda(AgendaMenuMessage::Weather(
                                WeatherMessage::LocationRenewed,
                            )),
                            config,
                            clock,
                            &self.location,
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
                    config,
                    clock,
                    &self.location,
                )
                .map(PanelMenusMessage::TopCenter),
            PanelMenusMessage::TopStart(message) => self
                .top_start
                .update(
                    message,
                    config,
                    clock,
                    &self.top_end.gaming.readings.gamepad_state.controllers,
                )
                .map(PanelMenusMessage::TopStart),
            PanelMenusMessage::TopCenter(message) => self
                .top_center
                .update(message, config, clock, &self.location)
                .map(PanelMenusMessage::TopCenter),
            PanelMenusMessage::TopEnd(message) => self
                .top_end
                .update(
                    message,
                    config,
                    clock,
                    TopEndParentState {
                        idle_chain: self
                            .bottom_end
                            .session
                            .idle_pause_groups
                            .chain_state
                            .idle_chain(),
                        desktop_entries: shell_readings.desktop_entries,
                        outputs: shell_readings.outputs,
                        icon_catalog: shell_readings.icon_catalog,
                    },
                )
                .map(PanelMenusMessage::TopEnd),
            PanelMenusMessage::BottomStart(message) => self
                .bottom_start
                .update(message, config, clock, shell_readings.icon_catalog)
                .map(PanelMenusMessage::BottomStart),
            PanelMenusMessage::BottomEnd(message) => self
                .bottom_end
                .update(message, config, clock, ())
                .map(PanelMenusMessage::BottomEnd),
            PanelMenusMessage::Shared(shared) => NodeAction::Batch(vec![
                self.top_start
                    .update(
                        TopStartMessage::Shared(shared.clone()),
                        config,
                        clock,
                        &self.top_end.gaming.readings.gamepad_state.controllers,
                    )
                    .map(PanelMenusMessage::TopStart),
                self.top_center
                    .update(
                        TopCenterMessage::Shared(shared.clone()),
                        config,
                        clock,
                        &self.location,
                    )
                    .map(PanelMenusMessage::TopCenter),
                self.top_end
                    .update(
                        TopEndMessage::Shared(shared.clone()),
                        config,
                        clock,
                        TopEndParentState {
                            idle_chain: self
                                .bottom_end
                                .session
                                .idle_pause_groups
                                .chain_state
                                .idle_chain(),
                            desktop_entries: shell_readings.desktop_entries,
                            outputs: shell_readings.outputs,
                            icon_catalog: shell_readings.icon_catalog,
                        },
                    )
                    .map(PanelMenusMessage::TopEnd),
                self.bottom_start
                    .update(
                        BottomStartMessage::Shared(shared.clone()),
                        config,
                        clock,
                        shell_readings.icon_catalog,
                    )
                    .map(PanelMenusMessage::BottomStart),
                self.bottom_end
                    .update(BottomEndMessage::Shared(shared.clone()), config, clock, ())
                    .map(PanelMenusMessage::BottomEnd),
            ]),
        }
    }

    pub fn subscription(
        &self,
        shell_readings: ShellReadings<'_>,
        config: &Config,
    ) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            self.top_start
                .subscription(
                    config,
                    &self.top_end.gaming.readings.gamepad_state.controllers,
                )
                .map(PanelMenusMessage::TopStart),
            self.top_center
                .subscription(config, &self.location)
                .map(PanelMenusMessage::TopCenter),
            self.top_end
                .subscription(
                    config,
                    TopEndParentState {
                        idle_chain: self
                            .bottom_end
                            .session
                            .idle_pause_groups
                            .chain_state
                            .idle_chain(),
                        desktop_entries: shell_readings.desktop_entries,
                        outputs: shell_readings.outputs,
                        icon_catalog: shell_readings.icon_catalog,
                    },
                )
                .map(PanelMenusMessage::TopEnd),
            self.bottom_start
                .subscription(config, shell_readings.icon_catalog)
                .map(PanelMenusMessage::BottomStart),
            self.bottom_end
                .subscription(config, ())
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
            self.top_center
                .agenda
                .bus_subscription(system_bus)
                .map(PanelMenusMessage::from),
        ])
    }

    pub fn load(&self, config: &Config, clock: Clock) -> Task<PanelMenusMessage> {
        Task::batch([
            Task::perform(StoredNodeStates::load(), |stored| {
                PanelMenusMessage::Shared(NodeStateMessage::Restore(Arc::new(stored)))
            }),
            DisplayMenu::load().map(PanelMenusMessage::from),
            self.bottom_start
                .settings
                .load()
                .map(PanelMenusMessage::from),
            self.top_center
                .agenda
                .load(config, clock)
                .map(PanelMenusMessage::from),
            self.bottom_end.session.load().map(PanelMenusMessage::from),
        ])
    }
}
