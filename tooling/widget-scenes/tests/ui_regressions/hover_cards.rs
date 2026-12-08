use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    hover_cards::HoverTarget, indicator_group_identity::IndicatorGroupFamily,
    menu_handles::node_key::NodeKey,
};
use sottomano_widget_scenes::{
    scenes::menu_tour_scenes,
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
