use sottomano_panel_nodes::group_menus::group_menu_state::{
    GroupMenuPin, GroupMenuTopic, PanelPin, PanelPinDuration,
};
use sottomano_surfaces::{
    hover_cards::HoverTarget,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::{Scene, indicator_group_scenes, menu_tour_scenes},
    script_steps::{Step, indicator_row},
    scripted_session::ScriptedSession,
    showcase_program::booting_clock,
};

use crate::snapshot_check::assert_matches_snapshot;

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn weather_forecast_card_shows_on_hover() {
    let mut session = ScriptedSession::start(&menu_tour_scenes::WEATHER_IN_AGENDA, booting_clock());
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        GroupMenuTopic::Agenda,
    ))));
    session.perform(&Step::PressText("Weather"));
    session.perform(&Step::Hover(indicator_row(
        IndicatorGroupFamily::Weather,
        "Temperature forecast",
    )));
    assert_matches_snapshot(&mut session, "hover_cards/weather_forecast");
}

#[test]
#[ignore = "slow screenshot snapshot; run with cargo test -- --ignored"]
fn top_panel_card_ends_in_its_title() {
    assert_pinned_card_matches(
        &menu_tour_scenes::HARDWARE_MENU,
        "Compute",
        &PanelPin {
            menu: GroupMenuTopic::Hardware,
            entry: GroupMenuPin::Group(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Compute)),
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
            menu: GroupMenuTopic::Session,
            entry: GroupMenuPin::Group(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::LoginSession,
            )),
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
    let mut session = ScriptedSession::start(scene, booting_clock());
    session.perform(&Step::Press(HoverTarget::Node(NodeKey::Menu(
        panel_pin.menu,
    ))));
    session.perform(&Step::HoverText(group_title));
    session.perform(&Step::PressPin(panel_pin.entry.clone()));
    session.perform(&Step::PressAway);
    session.perform(&Step::HoverPinned(panel_pin.clone()));
    assert_matches_snapshot(&mut session, snapshot_name);
}
