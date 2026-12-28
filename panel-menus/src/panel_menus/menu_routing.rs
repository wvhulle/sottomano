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
    BottomStartMessage,
    applications_menu::menu_routing::ApplicationsMenuMessage,
    settings_menu::{SettingsMenu, menu_routing::SettingsMenuMessage},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{NodeAction, NodeStateMessage},
    group_menus::group_menu_state::StoredNodeStates,
};
use sottomano_surfaces::{background_runtime::clock::Clock, menu_handles::menu_paths::BarKey};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};
use sottomano_toml_config::Config;
use sottomano_top_center_zone::{
    TopCenterMessage,
    agenda_menu::{
        menu_routing::AgendaMenuMessage,
        session_focus_group::{FocusSignal, SessionFocusMessage, TrackerMessage},
    },
};
use sottomano_top_end_zone::{
    TopEndMessage, display_menu::menu_routing::DisplayMenuMessage,
    gaming_menu::menu_routing::GamingMenuMessage, home_menu::menu_routing::HomeMenuMessage,
    media_menu::menu_routing::MediaMenuMessage,
    session_power_menu::menu_routing::SessionPowerMenuMessage,
};
use sottomano_top_start_zone::{
    TopStartMessage, hardware_menu::menu_routing::HardwareMenuMessage,
    network_menu::menu_routing::NetworkMenuMessage, storage_menu::menu_routing::StorageMenuMessage,
};

use super::{PanelMenus, ShellReadings, shared_menu_state::SharedMenuState};
use crate::panel_bars::{BarInput, bottom_bar::BottomBarMessage, top_bar::TopBarMessage};

#[derive(Debug, Clone)]
pub enum PanelMenusMessage {
    Location(Result<LocationUpdate, <LocationUpdateSource as Source>::SourceError>),
    Top(TopBarMessage),
    Bottom(BottomBarMessage),
    Shared(NodeStateMessage),
}

impl TryFrom<PanelMenusMessage> for TopBarMessage {
    type Error = PanelMenusMessage;

    fn try_from(message: PanelMenusMessage) -> Result<Self, PanelMenusMessage> {
        match message {
            PanelMenusMessage::Top(message) => Ok(message),
            PanelMenusMessage::Shared(shared) => Ok(TopBarMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<TopBarMessage> for PanelMenusMessage {
    fn from(message: TopBarMessage) -> Self {
        PanelMenusMessage::Top(message)
    }
}

impl TryFrom<PanelMenusMessage> for BottomBarMessage {
    type Error = PanelMenusMessage;

    fn try_from(message: PanelMenusMessage) -> Result<Self, PanelMenusMessage> {
        match message {
            PanelMenusMessage::Bottom(message) => Ok(message),
            PanelMenusMessage::Shared(shared) => Ok(BottomBarMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<BottomBarMessage> for PanelMenusMessage {
    fn from(message: BottomBarMessage) -> Self {
        PanelMenusMessage::Bottom(message)
    }
}

impl From<HardwareMenuMessage> for PanelMenusMessage {
    fn from(message: HardwareMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Hardware(message)))
    }
}

impl From<StorageMenuMessage> for PanelMenusMessage {
    fn from(message: StorageMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Storage(message)))
    }
}

impl From<NetworkMenuMessage> for PanelMenusMessage {
    fn from(message: NetworkMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Network(message)))
    }
}

impl From<AgendaMenuMessage> for PanelMenusMessage {
    fn from(message: AgendaMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::Center(TopCenterMessage::Agenda(message)))
    }
}

impl From<DisplayMenuMessage> for PanelMenusMessage {
    fn from(message: DisplayMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Display(message)))
    }
}

impl From<MediaMenuMessage> for PanelMenusMessage {
    fn from(message: MediaMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Media(message)))
    }
}

impl From<GamingMenuMessage> for PanelMenusMessage {
    fn from(message: GamingMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Gaming(message)))
    }
}

impl From<HomeMenuMessage> for PanelMenusMessage {
    fn from(message: HomeMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::Home(message)))
    }
}

impl From<SessionPowerMenuMessage> for PanelMenusMessage {
    fn from(message: SessionPowerMenuMessage) -> Self {
        PanelMenusMessage::Top(TopBarMessage::End(TopEndMessage::SessionPower(message)))
    }
}

impl From<ApplicationsMenuMessage> for PanelMenusMessage {
    fn from(message: ApplicationsMenuMessage) -> Self {
        PanelMenusMessage::Bottom(BottomBarMessage::Start(BottomStartMessage::Applications(
            message,
        )))
    }
}

impl From<SettingsMenuMessage> for PanelMenusMessage {
    fn from(message: SettingsMenuMessage) -> Self {
        PanelMenusMessage::Bottom(BottomBarMessage::Start(BottomStartMessage::Settings(
            message,
        )))
    }
}

impl From<VirtualizationMenuMessage> for PanelMenusMessage {
    fn from(message: VirtualizationMenuMessage) -> Self {
        PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Virtualization(
            message,
        )))
    }
}

impl From<ServicesMenuMessage> for PanelMenusMessage {
    fn from(message: ServicesMenuMessage) -> Self {
        PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Services(message)))
    }
}

impl From<SessionMenuMessage> for PanelMenusMessage {
    fn from(message: SessionMenuMessage) -> Self {
        PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(message)))
    }
}

impl PanelMenus {
    fn update_bar(
        &mut self,
        bar_key: BarKey,
        message: PanelMenusMessage,
        shell_readings: ShellReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        let input = BarInput {
            shared_state: &self.shared_state,
            shell_readings,
            clock,
        };
        match self.bars.get_mut(&bar_key) {
            Some(bar) => bar.update(message, input, config, clock),
            None => NodeAction::None,
        }
    }

    pub fn update(
        &mut self,
        message: PanelMenusMessage,
        shell_readings: ShellReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        let shared_change = self.shared_state.update(&message, config, clock);
        let routed = match message {
            PanelMenusMessage::Location(_) => self.update(
                PanelMenusMessage::from(AgendaMenuMessage::LocationRenewed),
                shell_readings,
                config,
                clock,
            ),
            PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(
                SessionMenuMessage::IdlePause(IdlePauseMessage::ScreenPowerChangedByIdleAction(
                    edge,
                )),
            ))) => self.update(
                PanelMenusMessage::from(AgendaMenuMessage::SessionFocus(
                    SessionFocusMessage::Tracker(TrackerMessage::Signal(FocusSignal::ScreenPower(
                        edge,
                    ))),
                )),
                shell_readings,
                config,
                clock,
            ),
            PanelMenusMessage::Top(_) => {
                self.update_bar(BarKey::Top, message, shell_readings, config, clock)
            }
            PanelMenusMessage::Bottom(_) => {
                self.update_bar(BarKey::Bottom, message, shell_readings, config, clock)
            }
            PanelMenusMessage::Shared(_) => {
                let input = BarInput {
                    shared_state: &self.shared_state,
                    shell_readings,
                    clock,
                };
                self.bars
                    .values_mut()
                    .map(|bar| bar.update(message.clone(), input, config, clock))
                    .collect()
            }
        };
        NodeAction::Batch(vec![shared_change, routed])
    }

    pub fn subscription<'menus>(
        &'menus self,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> Subscription<PanelMenusMessage> {
        Subscription::batch(
            [self.shared_state.subscription(config)]
                .into_iter()
                .chain(self.bar_subscriptions(shell_readings, config, clock)),
        )
    }

    pub fn load(config: &Config, clock: Clock) -> Task<PanelMenusMessage> {
        Task::batch([
            Task::perform(StoredNodeStates::load(), |stored| {
                PanelMenusMessage::Shared(NodeStateMessage::Restore(Arc::new(stored)))
            }),
            SharedMenuState::load(config, clock),
            SettingsMenu::load().map(PanelMenusMessage::from),
        ])
    }
}
