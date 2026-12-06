use std::time::Duration;

use bytesize::ByteSize;
use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            menu_routing::VirtualizationMenuMessage, waydroid_container_group::WaydroidGroupMessage,
        },
    },
    group_menus::group_menu_state::GroupMenuTopic,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    container_runtime_facts::ContainerMemoryUse,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    waydroid_container::{SessionLcdDensity, SessionUserName, WaydroidReadout, WaydroidState},
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Virtualization,
        position: sottomano_toml_config::screen_edges::Position::Top,
        families: vec![IndicatorGroupFamily::WaydroidContainer],
        messages: [WaydroidGroupMessage::Readout(
            SnapshotDelivery::fixture_delivered(
                Ok(WaydroidReadout {
                    state: WaydroidState::Session {
                        session_state: "RUNNING".to_owned(),
                        user_name: SessionUserName::Reported("wvhulle".to_owned()),
                        lcd_density: SessionLcdDensity::Reported("180".to_owned()),
                    },
                    memory_in_use: ContainerMemoryUse::Measured(ByteSize::mib(1_420)),
                }),
                DeliveryCadence::PeriodicPolling(PeriodicPolling::every(Duration::from_secs(5))),
            ),
        )]
        .into_iter()
        .map(|message| {
            PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
                VirtualizationMenuMessage::WaydroidContainer(message),
            ))
        })
        .collect(),
    }
}

pub fn group(config: &sottomano_toml_config::Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}
