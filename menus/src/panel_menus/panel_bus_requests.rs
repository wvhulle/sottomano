use crate::panel_menus::{
    agenda_menu::menu_routing::AgendaMenuBusRequest,
    display_menu::menu_routing::DisplayMenuBusRequest,
    hardware_menu::menu_routing::HardwareMenuBusRequest,
    media_menu::menu_routing::MediaMenuBusRequest, menu_routing::PanelMenusInteraction,
    network_menu::menu_routing::NetworkMenuBusRequest,
    services_menu::menu_routing::ServicesMenuBusRequest,
    session_menu::menu_routing::SessionMenuBusRequest,
};

#[derive(Debug, Clone, Copy)]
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
