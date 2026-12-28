use bytesize::ByteSize;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    virtualization_menu::{
        menu_routing::VirtualizationMenuMessage, waydroid_container_group::WaydroidGroupMessage,
    },
};
use sottomano_panel_menus::{
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomEndMenuKey},
};
use sottomano_system_readings::{
    container_runtime_facts::ContainerMemoryUse,
    waydroid_container::{SessionLcdDensity, SessionUserName, WaydroidReadout, WaydroidState},
};
use sottomano_toml_config::screen_edges::Position;

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(BottomEndMenuKey::Virtualization),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::WaydroidContainer],
        messages: [WaydroidGroupMessage::Readout(Ok(WaydroidReadout {
            state: WaydroidState::Session {
                session_state: "RUNNING".to_owned(),
                user_name: SessionUserName::Reported("wvhulle".to_owned()),
                lcd_density: SessionLcdDensity::Reported("180".to_owned()),
            },
            memory_in_use: ContainerMemoryUse::Measured(ByteSize::mib(1_420)),
        }))]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::WaydroidContainer(message),
            )))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
