use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;
use strum::IntoStaticStr;

use super::{
    PanelMenus,
    agenda_menu::menu_routing::{AgendaMenuBusRequest, AgendaMenuInteraction, AgendaMenuMessage},
    display_menu::menu_routing::{
        DisplayMenuBusRequest, DisplayMenuInteraction, DisplayMenuMessage,
    },
    gaming_menu::menu_routing::{GamingMenuInteraction, GamingMenuMessage},
    hardware_menu::menu_routing::{
        HardwareMenuBusRequest, HardwareMenuInteraction, HardwareMenuMessage,
    },
    media_menu::menu_routing::{MediaMenuBusRequest, MediaMenuInteraction, MediaMenuMessage},
    network_menu::menu_routing::{
        NetworkMenuBusRequest, NetworkMenuInteraction, NetworkMenuMessage,
    },
    services_menu::menu_routing::{
        ServicesMenuBusRequest, ServicesMenuInteraction, ServicesMenuMessage,
    },
    session_menu::{
        idle_pause_groups::IdlePauseMessage,
        menu_routing::{SessionMenuBusRequest, SessionMenuInteraction, SessionMenuMessage},
    },
    session_power_menu::menu_routing::{SessionPowerMenuInteraction, SessionPowerMenuMessage},
    settings_menu::menu_routing::{SettingsMenuInteraction, SettingsMenuMessage},
    storage_menu::menu_routing::{StorageMenuInteraction, StorageMenuMessage},
    virtualization_menu::menu_routing::{VirtualizationMenuInteraction, VirtualizationMenuMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::{group_menu_state::GroupMenuTopic, group_source_demand::GroupSourceDemand},
    panel_menus::menu_update::MenuUpdate,
};

#[derive(Debug, IntoStaticStr)]
pub enum PanelMenusMessage {
    Virtualization(VirtualizationMenuMessage),
    Storage(StorageMenuMessage),
    Gaming(GamingMenuMessage),
    Hardware(HardwareMenuMessage),
    Display(DisplayMenuMessage),
    Network(NetworkMenuMessage),
    Services(ServicesMenuMessage),
    Media(MediaMenuMessage),
    Settings(SettingsMenuMessage),
    Agenda(AgendaMenuMessage),
    Session(SessionMenuMessage),
    SessionPower(SessionPowerMenuMessage),
}

#[derive(Debug, Clone, IntoStaticStr)]
pub enum PanelMenusInteraction {
    Virtualization(VirtualizationMenuInteraction),
    Storage(StorageMenuInteraction),
    Gaming(GamingMenuInteraction),
    Hardware(HardwareMenuInteraction),
    Display(DisplayMenuInteraction),
    Network(NetworkMenuInteraction),
    Services(ServicesMenuInteraction),
    Media(MediaMenuInteraction),
    Settings(SettingsMenuInteraction),
    Agenda(AgendaMenuInteraction),
    Session(SessionMenuInteraction),
    SessionPower(SessionPowerMenuInteraction),
}

impl PanelMenus {
    pub fn update(
        &mut self,
        message: PanelMenusMessage,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<PanelMenusMessage> {
        match message {
            PanelMenusMessage::Agenda(AgendaMenuMessage::QuietChanged(change)) => {
                self.apply_quiet_change(change)
            }
            PanelMenusMessage::Session(SessionMenuMessage::IdlePause(
                IdlePauseMessage::ScreenPowerChangedByIdleAction(edge),
            )) => self.screen_power_changed(edge, config, clock),
            PanelMenusMessage::Virtualization(message) => self
                .virtualization
                .update(message, clock)
                .map(PanelMenusMessage::Virtualization),
            PanelMenusMessage::Storage(message) => self
                .storage
                .update(message, clock, &config.panel_menus.storage)
                .map(PanelMenusMessage::Storage),
            PanelMenusMessage::Gaming(message) => self
                .gaming
                .update(message, clock, &config.panel_menus.gaming.gamepad)
                .map(PanelMenusMessage::Gaming),
            PanelMenusMessage::Hardware(message) => self
                .hardware
                .update(message, clock, config)
                .map(PanelMenusMessage::Hardware),
            PanelMenusMessage::Display(message) => self
                .display
                .update(message, clock)
                .map(PanelMenusMessage::Display),
            PanelMenusMessage::Network(message) => self
                .network
                .update(message, clock, config)
                .map(PanelMenusMessage::Network),
            PanelMenusMessage::Services(message) => self
                .services
                .update(message, clock, config)
                .map(PanelMenusMessage::Services),
            PanelMenusMessage::Media(message) => self
                .media
                .update(message, clock, config)
                .map(PanelMenusMessage::Media),
            PanelMenusMessage::Settings(message) => self
                .settings
                .update(message)
                .map(PanelMenusMessage::Settings),
            PanelMenusMessage::Agenda(message) => self
                .agenda
                .update(message, clock, config)
                .map(PanelMenusMessage::Agenda),
            PanelMenusMessage::Session(message) => self
                .session
                .update(message, clock)
                .map(PanelMenusMessage::Session),
            PanelMenusMessage::SessionPower(message) => self
                .session_power
                .update(message)
                .map(PanelMenusMessage::SessionPower),
        }
    }

    pub fn interact(
        &mut self,
        interaction: PanelMenusInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<PanelMenusMessage> {
        match interaction {
            PanelMenusInteraction::Virtualization(interaction) => self
                .virtualization
                .interact(interaction)
                .map(PanelMenusMessage::Virtualization),
            PanelMenusInteraction::Storage(interaction) => self
                .storage
                .interact(interaction, &config.panel_menus.storage)
                .map(PanelMenusMessage::Storage),
            PanelMenusInteraction::Gaming(interaction) => self
                .gaming
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Gaming),
            PanelMenusInteraction::Hardware(interaction) => self
                .hardware
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Hardware),
            PanelMenusInteraction::Display(interaction) => self
                .display
                .interact(interaction, clock)
                .map(PanelMenusMessage::Display),
            PanelMenusInteraction::Network(interaction) => self
                .network
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Network),
            PanelMenusInteraction::Services(interaction) => self
                .services
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Services),
            PanelMenusInteraction::Media(interaction) => self
                .media
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Media),
            PanelMenusInteraction::Settings(interaction) => self
                .settings
                .interact(interaction)
                .map(PanelMenusMessage::Settings),
            PanelMenusInteraction::Agenda(interaction) => self
                .agenda
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Agenda),
            PanelMenusInteraction::Session(interaction) => self
                .session
                .interact(interaction, config, clock)
                .map(PanelMenusMessage::Session),
            PanelMenusInteraction::SessionPower(interaction) => self
                .session_power
                .interact(interaction)
                .map(PanelMenusMessage::SessionPower),
        }
    }

    pub fn topic_subscription(
        &self,
        topic: GroupMenuTopic,
        buses: Option<&DesktopBuses>,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<PanelMenusMessage> {
        let bus_subscription = match buses {
            Some(buses) => self.topic_bus_subscription(topic, buses, config, &source_demand),
            None => Subscription::none(),
        };
        Subscription::batch([
            self.topic_local_subscription(topic, buses, config, &source_demand),
            bus_subscription,
        ])
    }

    fn topic_local_subscription(
        &self,
        topic: GroupMenuTopic,
        buses: Option<&DesktopBuses>,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<PanelMenusMessage> {
        match topic {
            GroupMenuTopic::Virtualization => self
                .virtualization
                .subscription(&source_demand)
                .map(PanelMenusMessage::Virtualization),
            GroupMenuTopic::Storage => self
                .storage
                .subscription(&config.panel_menus.storage, &source_demand)
                .map(PanelMenusMessage::Storage),
            GroupMenuTopic::Gaming => self
                .gaming
                .subscription(&config.panel_menus.gaming.gamepad)
                .map(PanelMenusMessage::Gaming),
            GroupMenuTopic::Hardware => self
                .hardware
                .subscription(config, &source_demand)
                .map(PanelMenusMessage::Hardware),
            GroupMenuTopic::Display => self
                .display
                .subscription(buses)
                .map(PanelMenusMessage::Display),
            GroupMenuTopic::Services => self
                .services
                .subscription(buses, config)
                .map(PanelMenusMessage::Services),
            GroupMenuTopic::Media => self
                .media
                .subscription(config)
                .map(PanelMenusMessage::Media),
            GroupMenuTopic::Agenda => self
                .agenda
                .subscription(buses, config, &source_demand)
                .map(PanelMenusMessage::Agenda),
            GroupMenuTopic::Session => self.session.subscription().map(PanelMenusMessage::Session),
            GroupMenuTopic::Network
            | GroupMenuTopic::Settings
            | GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => Subscription::none(),
        }
    }

    fn topic_bus_subscription(
        &self,
        topic: GroupMenuTopic,
        buses: &DesktopBuses,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<PanelMenusMessage> {
        match topic {
            GroupMenuTopic::Virtualization => self
                .virtualization
                .bus_subscription(buses, &source_demand)
                .map(PanelMenusMessage::Virtualization),
            GroupMenuTopic::Storage => self
                .storage
                .bus_subscription(buses)
                .map(PanelMenusMessage::Storage),
            GroupMenuTopic::Gaming => self
                .gaming
                .bus_subscription(buses, &source_demand)
                .map(PanelMenusMessage::Gaming),
            GroupMenuTopic::Hardware => self
                .hardware
                .bus_subscription(buses)
                .map(PanelMenusMessage::Hardware),
            GroupMenuTopic::Display => self
                .display
                .bus_subscription(buses)
                .map(PanelMenusMessage::Display),
            GroupMenuTopic::Network => self
                .network
                .bus_subscription(buses, config, &source_demand)
                .map(PanelMenusMessage::Network),
            GroupMenuTopic::Services => self
                .services
                .bus_subscription(buses, config)
                .map(PanelMenusMessage::Services),
            GroupMenuTopic::Media => self
                .media
                .bus_subscription(buses, config, &source_demand)
                .map(PanelMenusMessage::Media),
            GroupMenuTopic::Agenda => self
                .agenda
                .bus_subscription(buses)
                .map(PanelMenusMessage::Agenda),
            GroupMenuTopic::Session => self
                .session
                .bus_subscription(buses, config)
                .map(PanelMenusMessage::Session),
            GroupMenuTopic::Settings
            | GroupMenuTopic::Applications
            | GroupMenuTopic::WindowMenuBar
            | GroupMenuTopic::SessionPower => Subscription::none(),
        }
    }

    pub fn load(&self, clock: Clock) -> Task<PanelMenusMessage> {
        Task::batch([
            self.gaming.load().map(PanelMenusMessage::Gaming),
            self.display.load().map(PanelMenusMessage::Display),
            self.settings.load().map(PanelMenusMessage::Settings),
            self.agenda.load(clock).map(PanelMenusMessage::Agenda),
            self.session.load().map(PanelMenusMessage::Session),
            self.session_power
                .load()
                .map(PanelMenusMessage::SessionPower),
        ])
    }

    pub fn on_buses(
        &mut self,
        request: PanelMenusBusRequest,
        buses: &DesktopBuses,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<PanelMenusMessage> {
        match request {
            PanelMenusBusRequest::Hardware(request) => self
                .hardware
                .on_buses(request, buses, config, clock)
                .map(PanelMenusMessage::Hardware),
            PanelMenusBusRequest::Display(request) => self
                .display
                .on_buses(request, buses)
                .map(PanelMenusMessage::Display),
            PanelMenusBusRequest::Network(request) => self
                .network
                .on_buses(request, buses, config, clock)
                .map(PanelMenusMessage::Network),
            PanelMenusBusRequest::Services(request) => self
                .services
                .on_buses(request, buses, config, clock)
                .map(PanelMenusMessage::Services),
            PanelMenusBusRequest::Media(request) => self
                .media
                .on_buses(request, buses)
                .map(PanelMenusMessage::Media),
            PanelMenusBusRequest::Agenda(request) => self
                .agenda
                .on_buses(request, buses)
                .map(PanelMenusMessage::Agenda),
            PanelMenusBusRequest::Session(request) => self
                .session
                .on_buses(request, buses, config, clock)
                .map(PanelMenusMessage::Session),
        }
    }
}

#[derive(Debug, Clone)]
pub enum PanelMenusBusRequest {
    Hardware(HardwareMenuBusRequest),
    Display(DisplayMenuBusRequest),
    Network(NetworkMenuBusRequest),
    Services(ServicesMenuBusRequest),
    Media(MediaMenuBusRequest),
    Agenda(AgendaMenuBusRequest),
    Session(SessionMenuBusRequest),
}

impl TryFrom<PanelMenusInteraction> for PanelMenusBusRequest {
    type Error = PanelMenusInteraction;

    fn try_from(interaction: PanelMenusInteraction) -> Result<Self, Self::Error> {
        match interaction {
            PanelMenusInteraction::Hardware(interaction) => {
                HardwareMenuBusRequest::try_from(interaction)
                    .map(Self::Hardware)
                    .map_err(PanelMenusInteraction::Hardware)
            }
            PanelMenusInteraction::Display(interaction) => {
                DisplayMenuBusRequest::try_from(interaction)
                    .map(Self::Display)
                    .map_err(PanelMenusInteraction::Display)
            }
            PanelMenusInteraction::Network(interaction) => {
                NetworkMenuBusRequest::try_from(interaction)
                    .map(Self::Network)
                    .map_err(PanelMenusInteraction::Network)
            }
            PanelMenusInteraction::Services(interaction) => {
                ServicesMenuBusRequest::try_from(interaction)
                    .map(Self::Services)
                    .map_err(PanelMenusInteraction::Services)
            }
            PanelMenusInteraction::Media(interaction) => MediaMenuBusRequest::try_from(interaction)
                .map(Self::Media)
                .map_err(PanelMenusInteraction::Media),
            PanelMenusInteraction::Agenda(interaction) => {
                AgendaMenuBusRequest::try_from(interaction)
                    .map(Self::Agenda)
                    .map_err(PanelMenusInteraction::Agenda)
            }
            PanelMenusInteraction::Session(interaction) => {
                SessionMenuBusRequest::try_from(interaction)
                    .map(Self::Session)
                    .map_err(PanelMenusInteraction::Session)
            }
            local => Err(local),
        }
    }
}

impl From<PanelMenusInteraction> for IndicatorGroupInteraction {
    fn from(interaction: PanelMenusInteraction) -> Self {
        IndicatorGroupInteraction::PanelMenus(interaction)
    }
}
