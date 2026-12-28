use iced::{Subscription, Task};
use sottomano_bottom_start_zone::{
    BottomStartMessage, settings_menu::shell_settings::ShellSettings,
};
use sottomano_panel_nodes::group_indicators::node_tree::{NodeAction, NodeStateMessage};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    weather::situo_location_fix::LocationUpdateSource,
};
use sottomano_top_end_zone::{
    TopEndMessage,
    display_menu::{
        dark_mode_group::{DarkModeMessage, dark_mode_control::DarkModeControl},
        menu_routing::DisplayMenuMessage,
    },
};

use super::menu_routing::PanelMenusMessage;

pub struct SharedMenuState {
    pub location: LatestSourceValue<LocationUpdateSource>,
    pub shell_settings: ShellSettings,
    pub dark_mode: DarkModeControl,
}

fn dark_mode_message(message: DarkModeMessage) -> PanelMenusMessage {
    PanelMenusMessage::from(DisplayMenuMessage::DarkMode(message))
}

impl SharedMenuState {
    #[must_use]
    pub fn new(compositor_rules: CompositorRulesFile, clock: Clock) -> Self {
        Self {
            location: LatestSourceValue::default(),
            shell_settings: ShellSettings::from(compositor_rules),
            dark_mode: DarkModeControl::from(clock),
        }
    }

    pub fn load() -> Task<PanelMenusMessage> {
        DarkModeControl::load().map(dark_mode_message)
    }

    pub fn subscription() -> Subscription<PanelMenusMessage> {
        DarkModeControl::subscription().map(dark_mode_message)
    }

    pub fn system_bus_subscription(system_bus: &SystemBus) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            source_subscription(LocationUpdateSource {
                system_bus: system_bus.clone(),
            })
            .map(PanelMenusMessage::Location),
            DarkModeControl::resume_subscription(system_bus).map(dark_mode_message),
        ])
    }

    pub fn update(
        &mut self,
        message: &PanelMenusMessage,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        match message {
            PanelMenusMessage::Location(delivery) => {
                self.location.receive(delivery.clone(), clock);
                self.dark_mode
                    .update(DarkModeMessage::LocationFix(delivery.clone()), clock)
                    .map(dark_mode_message)
            }
            PanelMenusMessage::BottomStart(BottomStartMessage::Settings(message)) => self
                .shell_settings
                .update(message.clone())
                .map(PanelMenusMessage::from),
            PanelMenusMessage::TopEnd(TopEndMessage::Display(DisplayMenuMessage::DarkMode(
                message,
            ))) => self
                .dark_mode
                .update(message.clone(), clock)
                .map(dark_mode_message),
            PanelMenusMessage::Shared(shared) => {
                if let NodeStateMessage::Focus(focus) = shared {
                    self.shell_settings.close_hidden_sliders(focus);
                }
                self.dark_mode
                    .shared_change(shared, clock)
                    .map(dark_mode_message)
            }
            _ => NodeAction::None,
        }
    }
}
