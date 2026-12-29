use corredo::press_actions::{Gesture, MouseGesture};
use iced::{
    Element,
    mouse::Interaction,
    widget::{mouse_area, text},
};
use iced_test::simulator;
use sottomano_panel_nodes::group_indicators::indicator_gestures::panel_element_pressed_by;

#[derive(Debug, Clone, PartialEq, Eq)]
enum PanelBarPress {
    ItemPressed,
    GroupsDismissed,
}

#[test]
fn pressed_panel_item_keeps_groups_expanded() {
    let panel_item: Element<'_, PanelBarPress> = panel_element_pressed_by(
        text("toggle").into(),
        &[Gesture::new(
            MouseGesture::LeftClick,
            "toggle",
            PanelBarPress::ItemPressed,
        )],
        Interaction::Pointer,
    );
    let panel_bar: Element<'_, PanelBarPress> = mouse_area(panel_item)
        .on_press(PanelBarPress::GroupsDismissed)
        .into();
    let mut bar_simulator = simulator(panel_bar);
    bar_simulator
        .click("toggle")
        .expect("the panel item is laid out");
    let sent_presses: Vec<PanelBarPress> = bar_simulator.into_messages().collect();
    assert_eq!(sent_presses, [PanelBarPress::ItemPressed]);
}
