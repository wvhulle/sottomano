use iced::{Subscription, Task};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;

use super::{
    DisplayMenu,
    color_temperature_group::{
        ColorTemperatureBusRequest, ColorTemperatureGroup, ColorTemperatureInteraction,
        ColorTemperatureMessage,
    },
    dark_mode_group::{DarkModeGroup, DarkModeInteraction, DarkModeMessage},
    monitor_group::{MonitorBusRequest, MonitorGroup, MonitorInteraction, MonitorMessage},
    wallpaper_group::WallpaperMessage,
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum DisplayMenuMessage {
    Wallpaper(WallpaperMessage),
    Monitor(MonitorMessage),
    ColorTemperature(ColorTemperatureMessage),
    DarkMode(DarkModeMessage),
}

#[derive(Debug, Clone)]
pub enum DisplayMenuInteraction {
    Monitor(MonitorInteraction),
    ColorTemperature(ColorTemperatureInteraction),
    DarkMode(DarkModeInteraction),
}

impl DisplayMenu {
    pub fn update(
        &mut self,
        message: DisplayMenuMessage,
        clock: Clock,
    ) -> MenuUpdate<DisplayMenuMessage> {
        match message {
            DisplayMenuMessage::Wallpaper(delivery) => {
                MenuUpdate::from(self.wallpaper_group.update(delivery, clock))
                    .map(DisplayMenuMessage::Wallpaper)
            }
            DisplayMenuMessage::Monitor(delivery) => {
                MenuUpdate::from(self.monitor_group.update(delivery, clock))
                    .map(DisplayMenuMessage::Monitor)
            }
            DisplayMenuMessage::ColorTemperature(delivery) => {
                MenuUpdate::from(self.color_temperature_group.update(delivery, clock))
                    .map(DisplayMenuMessage::ColorTemperature)
            }
            DisplayMenuMessage::DarkMode(delivery) => {
                MenuUpdate::from(self.dark_mode_group.update(delivery, clock))
                    .map(DisplayMenuMessage::DarkMode)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: DisplayMenuInteraction,
        clock: Clock,
    ) -> MenuUpdate<DisplayMenuMessage> {
        match interaction {
            DisplayMenuInteraction::Monitor(interaction) => {
                MenuUpdate::from(self.monitor_group.interact(interaction))
                    .map(DisplayMenuMessage::Monitor)
            }
            DisplayMenuInteraction::ColorTemperature(interaction) => {
                MenuUpdate::from(self.color_temperature_group.interact(interaction))
                    .map(DisplayMenuMessage::ColorTemperature)
            }
            DisplayMenuInteraction::DarkMode(interaction) => {
                MenuUpdate::from(self.dark_mode_group.interact(interaction, clock))
                    .map(DisplayMenuMessage::DarkMode)
            }
        }
    }

    pub fn load(&self) -> Task<DisplayMenuMessage> {
        Task::batch([DarkModeGroup::load().map(DisplayMenuMessage::DarkMode)])
    }

    pub fn subscription(&self, buses: Option<&DesktopBuses>) -> Subscription<DisplayMenuMessage> {
        Subscription::batch([
            self.wallpaper_group
                .subscription(buses)
                .map(DisplayMenuMessage::Wallpaper),
            DarkModeGroup::subscription().map(DisplayMenuMessage::DarkMode),
        ])
    }

    pub fn bus_subscription(&self, buses: &DesktopBuses) -> Subscription<DisplayMenuMessage> {
        Subscription::batch([
            MonitorGroup::subscription(buses).map(DisplayMenuMessage::Monitor),
            DarkModeGroup::resume_subscription(buses).map(DisplayMenuMessage::DarkMode),
            self.color_temperature_group
                .subscription(buses)
                .map(DisplayMenuMessage::ColorTemperature),
        ])
    }
}

#[derive(Debug, Clone, Copy)]
pub enum DisplayMenuBusRequest {
    Monitor(MonitorBusRequest),
    ColorTemperature(ColorTemperatureBusRequest),
}

impl TryFrom<DisplayMenuInteraction> for DisplayMenuBusRequest {
    type Error = DisplayMenuInteraction;

    fn try_from(interaction: DisplayMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            DisplayMenuInteraction::Monitor(MonitorInteraction::OnBuses(request)) => {
                Ok(Self::Monitor(request))
            }
            DisplayMenuInteraction::ColorTemperature(ColorTemperatureInteraction::OnBuses(
                request,
            )) => Ok(Self::ColorTemperature(request)),
            local => Err(local),
        }
    }
}

impl DisplayMenu {
    pub fn on_buses(
        &mut self,
        request: DisplayMenuBusRequest,
        buses: &DesktopBuses,
    ) -> MenuUpdate<DisplayMenuMessage> {
        match request {
            DisplayMenuBusRequest::Monitor(request) => {
                MenuUpdate::from(MonitorGroup::on_buses(request, buses))
                    .map(DisplayMenuMessage::Monitor)
            }
            DisplayMenuBusRequest::ColorTemperature(request) => {
                MenuUpdate::from(ColorTemperatureGroup::on_buses(request, buses))
                    .map(DisplayMenuMessage::ColorTemperature)
            }
        }
    }
}

impl From<DisplayMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: DisplayMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Display(interaction))
    }
}

impl From<MonitorInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MonitorInteraction) -> Self {
        IndicatorGroupInteraction::from(DisplayMenuInteraction::Monitor(interaction))
    }
}

impl From<ColorTemperatureInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ColorTemperatureInteraction) -> Self {
        IndicatorGroupInteraction::from(DisplayMenuInteraction::ColorTemperature(interaction))
    }
}

impl From<DarkModeInteraction> for IndicatorGroupInteraction {
    fn from(interaction: DarkModeInteraction) -> Self {
        IndicatorGroupInteraction::from(DisplayMenuInteraction::DarkMode(interaction))
    }
}

impl From<WallpaperMessage> for PanelMenusMessage {
    fn from(message: WallpaperMessage) -> Self {
        PanelMenusMessage::Display(DisplayMenuMessage::Wallpaper(message))
    }
}

impl From<MonitorMessage> for PanelMenusMessage {
    fn from(message: MonitorMessage) -> Self {
        PanelMenusMessage::Display(DisplayMenuMessage::Monitor(message))
    }
}

impl From<ColorTemperatureMessage> for PanelMenusMessage {
    fn from(message: ColorTemperatureMessage) -> Self {
        PanelMenusMessage::Display(DisplayMenuMessage::ColorTemperature(message))
    }
}

impl From<DarkModeMessage> for PanelMenusMessage {
    fn from(message: DarkModeMessage) -> Self {
        PanelMenusMessage::Display(DisplayMenuMessage::DarkMode(message))
    }
}
