use iced::Task;

use super::{
    SettingsMenu,
    compositor_styling_group::CompositorStylingMessage,
    notification_settings_group::{NotificationSettingsGroup, NotificationSettingsMessage},
    panel_settings_group::{PanelSettingsGroup, PanelSettingsMessage},
    screen_edge_group::{ScreenEdgeGroup, ScreenEdgeMessage},
    sidebar_settings_group::{SidebarSettingsGroup, SidebarSettingsMessage},
    tooltip_settings_group::{TooltipSettingsGroup, TooltipSettingsMessage},
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum SettingsMenuMessage {
    PanelSettings(PanelSettingsMessage),
    SidebarSettings(SidebarSettingsMessage),
    NotificationSettings(NotificationSettingsMessage),
    TooltipSettings(TooltipSettingsMessage),
    CompositorStyling(CompositorStylingMessage),
    ScreenEdge(ScreenEdgeMessage),
}

#[derive(Debug, Clone)]
pub enum SettingsMenuInteraction {
    PanelSettings(PanelSettingsMessage),
    SidebarSettings(SidebarSettingsMessage),
    NotificationSettings(NotificationSettingsMessage),
    TooltipSettings(TooltipSettingsMessage),
    CompositorStyling(CompositorStylingMessage),
    ScreenEdge(ScreenEdgeMessage),
}

impl SettingsMenu {
    pub fn update(&mut self, message: SettingsMenuMessage) -> MenuUpdate<SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::PanelSettings(delivery) => {
                MenuUpdate::from(self.panel_settings_group.update(delivery))
                    .map(SettingsMenuMessage::PanelSettings)
            }
            SettingsMenuMessage::SidebarSettings(delivery) => self
                .sidebar_settings_group
                .update(delivery)
                .map(SettingsMenuMessage::SidebarSettings),
            SettingsMenuMessage::NotificationSettings(delivery) => {
                MenuUpdate::from(self.notification_settings_group.update(delivery))
                    .map(SettingsMenuMessage::NotificationSettings)
            }
            SettingsMenuMessage::TooltipSettings(delivery) => {
                MenuUpdate::from(self.tooltip_settings_group.update(delivery))
                    .map(SettingsMenuMessage::TooltipSettings)
            }
            SettingsMenuMessage::CompositorStyling(delivery) => {
                MenuUpdate::from(self.compositor_styling_group.update(delivery))
                    .map(SettingsMenuMessage::CompositorStyling)
            }
            SettingsMenuMessage::ScreenEdge(delivery) => {
                MenuUpdate::from(self.screen_edge_group.update(delivery))
                    .map(SettingsMenuMessage::ScreenEdge)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: SettingsMenuInteraction,
    ) -> MenuUpdate<SettingsMenuMessage> {
        match interaction {
            SettingsMenuInteraction::PanelSettings(interaction) => {
                MenuUpdate::from(self.panel_settings_group.update(interaction))
                    .map(SettingsMenuMessage::PanelSettings)
            }
            SettingsMenuInteraction::SidebarSettings(interaction) => self
                .sidebar_settings_group
                .update(interaction)
                .map(SettingsMenuMessage::SidebarSettings),
            SettingsMenuInteraction::NotificationSettings(interaction) => {
                MenuUpdate::from(self.notification_settings_group.update(interaction))
                    .map(SettingsMenuMessage::NotificationSettings)
            }
            SettingsMenuInteraction::TooltipSettings(interaction) => {
                MenuUpdate::from(self.tooltip_settings_group.update(interaction))
                    .map(SettingsMenuMessage::TooltipSettings)
            }
            SettingsMenuInteraction::CompositorStyling(interaction) => {
                MenuUpdate::from(self.compositor_styling_group.update(interaction))
                    .map(SettingsMenuMessage::CompositorStyling)
            }
            SettingsMenuInteraction::ScreenEdge(interaction) => {
                MenuUpdate::from(self.screen_edge_group.update(interaction))
                    .map(SettingsMenuMessage::ScreenEdge)
            }
        }
    }

    pub fn load(&self) -> Task<SettingsMenuMessage> {
        Task::batch([
            PanelSettingsGroup::load().map(SettingsMenuMessage::PanelSettings),
            SidebarSettingsGroup::load().map(SettingsMenuMessage::SidebarSettings),
            NotificationSettingsGroup::load().map(SettingsMenuMessage::NotificationSettings),
            TooltipSettingsGroup::load().map(SettingsMenuMessage::TooltipSettings),
            self.compositor_styling_group
                .load()
                .map(SettingsMenuMessage::CompositorStyling),
            ScreenEdgeGroup::load().map(SettingsMenuMessage::ScreenEdge),
        ])
    }
}

impl From<SettingsMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SettingsMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Settings(interaction))
    }
}

impl From<PanelSettingsMessage> for IndicatorGroupInteraction {
    fn from(interaction: PanelSettingsMessage) -> Self {
        IndicatorGroupInteraction::from(SettingsMenuInteraction::PanelSettings(interaction))
    }
}

impl From<SidebarSettingsMessage> for IndicatorGroupInteraction {
    fn from(interaction: SidebarSettingsMessage) -> Self {
        IndicatorGroupInteraction::from(SettingsMenuInteraction::SidebarSettings(interaction))
    }
}

impl From<NotificationSettingsMessage> for IndicatorGroupInteraction {
    fn from(interaction: NotificationSettingsMessage) -> Self {
        IndicatorGroupInteraction::from(SettingsMenuInteraction::NotificationSettings(interaction))
    }
}

impl From<TooltipSettingsMessage> for IndicatorGroupInteraction {
    fn from(interaction: TooltipSettingsMessage) -> Self {
        IndicatorGroupInteraction::from(SettingsMenuInteraction::TooltipSettings(interaction))
    }
}

impl From<CompositorStylingMessage> for IndicatorGroupInteraction {
    fn from(interaction: CompositorStylingMessage) -> Self {
        IndicatorGroupInteraction::from(SettingsMenuInteraction::CompositorStyling(interaction))
    }
}

impl From<ScreenEdgeMessage> for IndicatorGroupInteraction {
    fn from(interaction: ScreenEdgeMessage) -> Self {
        IndicatorGroupInteraction::from(SettingsMenuInteraction::ScreenEdge(interaction))
    }
}

impl From<PanelSettingsMessage> for PanelMenusMessage {
    fn from(message: PanelSettingsMessage) -> Self {
        PanelMenusMessage::Settings(SettingsMenuMessage::PanelSettings(message))
    }
}

impl From<SidebarSettingsMessage> for PanelMenusMessage {
    fn from(message: SidebarSettingsMessage) -> Self {
        PanelMenusMessage::Settings(SettingsMenuMessage::SidebarSettings(message))
    }
}

impl From<NotificationSettingsMessage> for PanelMenusMessage {
    fn from(message: NotificationSettingsMessage) -> Self {
        PanelMenusMessage::Settings(SettingsMenuMessage::NotificationSettings(message))
    }
}

impl From<TooltipSettingsMessage> for PanelMenusMessage {
    fn from(message: TooltipSettingsMessage) -> Self {
        PanelMenusMessage::Settings(SettingsMenuMessage::TooltipSettings(message))
    }
}

impl From<CompositorStylingMessage> for PanelMenusMessage {
    fn from(message: CompositorStylingMessage) -> Self {
        PanelMenusMessage::Settings(SettingsMenuMessage::CompositorStyling(message))
    }
}

impl From<ScreenEdgeMessage> for PanelMenusMessage {
    fn from(message: ScreenEdgeMessage) -> Self {
        PanelMenusMessage::Settings(SettingsMenuMessage::ScreenEdge(message))
    }
}
