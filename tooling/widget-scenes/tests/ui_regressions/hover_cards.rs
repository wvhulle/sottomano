use sottomano_panel_nodes::group_menus::group_menu_state::{
    GroupMenuPin, PanelPin, PanelPinDuration,
};
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    indicator_keys::{
        protection_indicators::ProtectionIndicatorKey, weather_indicators::WeatherIndicatorKey,
    },
    menu_handles::{
        menu_group_keys::{HardwareGroupKey, SessionGroupKey},
        menu_paths::{BottomMenuPath, MenuPath, TopMenuPath},
        node_key::NodeKey,
        zone_menu_keys::{BottomEndMenuKey, TopCenterMenuKey, TopStartMenuKey},
    },
    node_paths::{
        IndicatorPath, agenda_paths::AgendaIndicatorPath, group_paths::GroupPath,
        services_paths::ServicesIndicatorPath,
    },
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_widget_scenes::{
    scenes::{Scene, indicator_group_scenes, menu_tour_scenes},
    script_steps::Step,
    scripted_session::ScriptedSession,
    showcase_program::booting_clock,
};

use crate::snapshot_check::assert_matches_snapshot;

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn weather_forecast_card_shows_on_hover() {
    let mut session = ScriptedSession::start(
        &menu_tour_scenes::WEATHER_IN_AGENDA,
        booting_clock(),
        ColorMode::Dark,
    );
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        MenuPath::Top(TopMenuPath::Center(TopCenterMenuKey::Agenda)),
    ))));
    session.perform(&Step::PressText("Weather"));
    session.perform(&Step::HoverRow(|| {
        IndicatorPath::from(AgendaIndicatorPath::Weather(
            WeatherIndicatorKey::OutsideTemperature,
        ))
    }));
    assert_matches_snapshot(&mut session, "hover_cards/weather_forecast");
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn top_panel_card_ends_in_its_title() {
    assert_pinned_card_matches(
        &menu_tour_scenes::HARDWARE_MENU,
        "Compute",
        &PanelPin {
            menu: MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::Hardware)),
            entry: GroupMenuPin::Group(GroupPath::from(HardwareGroupKey::Compute)),
            duration: PanelPinDuration::Permanent,
        },
        "hover_cards/pinned_on_top_panel",
    );
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn bottom_panel_card_starts_with_its_title() {
    assert_pinned_card_matches(
        &indicator_group_scenes::LOGIN_SESSION_KERNEL,
        "Login session",
        &PanelPin {
            menu: MenuPath::Bottom(BottomMenuPath::End(BottomEndMenuKey::Session)),
            entry: GroupMenuPin::Group(GroupPath::from(SessionGroupKey::LoginSession)),
            duration: PanelPinDuration::Permanent,
        },
        "hover_cards/pinned_on_bottom_panel",
    );
}

fn assert_pinned_card_matches(
    scene: &'static Scene,
    group_title: &'static str,
    panel_pin: &PanelPin,
    snapshot_name: &str,
) {
    let mut session = ScriptedSession::start(scene, booting_clock(), ColorMode::Dark);
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        panel_pin.menu,
    ))));
    session.perform(&Step::HoverText(group_title));
    session.perform(&Step::PressPin(panel_pin.entry.clone()));
    session.perform(&Step::PressAway);
    session.perform(&Step::HoverPinned(panel_pin.clone()));
    assert_matches_snapshot(&mut session, snapshot_name);
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn malware_protection_card_names_the_latest_detection() {
    let mut session = ScriptedSession::start(
        &indicator_group_scenes::CLAMAV_PROTECTION_DETECTION,
        booting_clock(),
        ColorMode::Dark,
    );
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        MenuPath::Bottom(BottomMenuPath::End(BottomEndMenuKey::Services)),
    ))));
    session.perform(&Step::PressText("Malware protection"));
    session.perform(&Step::HoverRow(|| {
        IndicatorPath::from(ServicesIndicatorPath::ClamavProtection(
            ProtectionIndicatorKey::UnresolvedDetections,
        ))
    }));
    assert_matches_snapshot(&mut session, "hover_cards/malware_protection_detection");
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn malware_protection_card_shows_when_reductions_end() {
    let mut session = ScriptedSession::start(
        &indicator_group_scenes::CLAMAV_PROTECTION_DETECTION,
        booting_clock(),
        ColorMode::Dark,
    );
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        MenuPath::Bottom(BottomMenuPath::End(BottomEndMenuKey::Services)),
    ))));
    session.perform(&Step::PressText("Malware protection"));
    session.perform(&Step::HoverRow(|| {
        IndicatorPath::from(ServicesIndicatorPath::ClamavProtection(
            ProtectionIndicatorKey::ProtectionState,
        ))
    }));
    assert_matches_snapshot(&mut session, "hover_cards/malware_protection_reductions");
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn clear_malware_protection_card_reports_nothing_detected() {
    let mut session = ScriptedSession::start(
        &indicator_group_scenes::CLAMAV_PROTECTION_CLEAR,
        booting_clock(),
        ColorMode::Dark,
    );
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        MenuPath::Bottom(BottomMenuPath::End(BottomEndMenuKey::Services)),
    ))));
    session.perform(&Step::PressText("Malware protection"));
    session.perform(&Step::HoverRow(|| {
        IndicatorPath::from(ServicesIndicatorPath::ClamavProtection(
            ProtectionIndicatorKey::SignatureFreshness,
        ))
    }));
    assert_matches_snapshot(&mut session, "hover_cards/malware_protection_clear");
}
