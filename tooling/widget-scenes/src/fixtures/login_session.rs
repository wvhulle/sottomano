use std::num::NonZeroU32;

use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{
        login_session_group::{LoginSessionMessage, LoginSessionReading},
        menu_routing::SessionMenuMessage,
    },
};
use sottomano_panel_menus::{
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::BottomEndMenuKey},
};
use sottomano_system_ids::UserId;
use sottomano_system_readings::{
    host_machine_identity::hostname1_os_identity::{Chassis, OperatingSystemIdentity},
    login_session_presence::logind_session_facts::{SessionIdentity, VirtualTerminal},
    systemd_units_journal::graphical_session_target::{DesktopName, GraphicalSession, Xwayland},
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

const fn indicator_reading(
    key: LoginSessionIndicatorKey,
    reading: LoginSessionReading,
) -> LoginSessionMessage {
    LoginSessionMessage::Indicator(KeyedChildEvent {
        key,
        event: ChildEvent::Node(reading),
    })
}

fn session_message(message: LoginSessionMessage) -> PanelMenusMessage {
    PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(
        SessionMenuMessage::LoginSession(message),
    )))
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(BottomEndMenuKey::Session),
        position: Position::Bottom,
        families: vec![IndicatorGroupFamily::LoginSession],
        messages: session_indicators()
            .into_iter()
            .map(session_message)
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

fn session_indicators() -> [LoginSessionMessage; 2] {
    [
        indicator_reading(
            LoginSessionIndicatorKey::Kernel,
            LoginSessionReading::System(Ok(OperatingSystemIdentity {
                hostname: "workstation".to_owned(),
                kernel: "6.18.2".to_owned(),
                operating_system: "NixOS 26.05 (Yarara)".to_owned(),
                distribution_ids: vec!["nixos".to_owned()],
                chassis: Chassis::Desktop,
            })),
        ),
        LoginSessionMessage::Identity(Ok(SessionIdentity {
            user: "demo".to_owned(),
            uid: UserId::known(1000),
            seat: "seat0".to_owned(),
            virtual_terminal: VirtualTerminal::Console(
                NonZeroU32::new(2).expect("the showcase console number is not zero"),
            ),
            login_manager: "greetd".to_owned(),
            desktop: DesktopName::Named("niri".to_owned()),
            session_type: "wayland".to_owned(),
        })),
    ]
}

pub fn on_hover() -> Vec<PanelMenusMessage> {
    vec![session_message(indicator_reading(
        LoginSessionIndicatorKey::Compositor,
        LoginSessionReading::Graphical(Ok(niri_graphical_session())),
    ))]
}

fn niri_graphical_session() -> GraphicalSession {
    GraphicalSession {
        current_desktop: DesktopName::Named("niri".to_owned()),
        session_desktop: DesktopName::Named("niri".to_owned()),
        wayland_display: "wayland-1".to_owned(),
        x11_display: Xwayland::Serving(":0".to_owned()),
    }
}
