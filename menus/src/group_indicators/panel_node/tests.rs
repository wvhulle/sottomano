use corredo::popovers::NestedMenuAction;
use iced::{Element, Subscription, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_toml_config::severity::Severity;

use super::{NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode, live_alerts};
use crate::{
    group_indicators::indicator_group_content::GroupEvent,
    group_menus::group_menu_state::{GroupMenuState, GroupMenuTopic, OpenGroupMenu},
    panel_menus::menu_routing::PanelMenusMessage,
};

struct FixtureNode {
    key: NodeKey,
    severity: Severity,
    children: Vec<FixtureNode>,
}

impl PanelNode<'static> for FixtureNode {
    type Child = FixtureNode;

    fn key(&self) -> NodeKey {
        self.key.clone()
    }

    fn sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::none()
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts {
            severity: self.severity,
            ..NodeAlerts::default()
        }
    }

    fn children(&self) -> Vec<FixtureNode> {
        self.children
            .iter()
            .map(|child| FixtureNode {
                key: child.key.clone(),
                severity: child.severity,
                children: Vec::new(),
            })
            .collect()
    }

    fn view(self, _placement: NodePlacement, _clock: Clock) -> Element<'static, GroupEvent> {
        Space::new().into()
    }
}

fn gaming_menu_with_critical_group() -> FixtureNode {
    FixtureNode {
        key: NodeKey::Menu(GroupMenuTopic::Gaming),
        severity: Severity::Normal,
        children: vec![FixtureNode {
            key: NodeKey::Group(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Gamepad)),
            severity: Severity::Critical,
            children: Vec::new(),
        }],
    }
}

fn menus_showing(topic: GroupMenuTopic) -> GroupMenuState {
    let mut group_menus = GroupMenuState::default();
    group_menus.track_open_menu(
        Some(OpenGroupMenu {
            topic,
            families: Vec::new(),
        }),
        Clock::real().instant,
    );
    group_menus
}

#[test]
fn a_closed_menu_raises_only_its_own_alerts() {
    let alerts = live_alerts(
        &gaming_menu_with_critical_group(),
        &GroupMenuState::default(),
        Clock::real(),
    );
    assert_eq!(alerts.severity, Severity::Normal);
}

#[test]
fn an_open_menu_raises_the_alerts_of_its_groups() {
    let alerts = live_alerts(
        &gaming_menu_with_critical_group(),
        &menus_showing(GroupMenuTopic::Gaming),
        Clock::real(),
    );
    assert_eq!(alerts.severity, Severity::Critical);
}

#[test]
fn only_the_shown_menu_is_opened() {
    let group_menus = menus_showing(GroupMenuTopic::Gaming);
    assert_eq!(
        group_menus.opening(&NodeKey::Menu(GroupMenuTopic::Gaming)),
        NodeOpening::Opened
    );
    assert_eq!(
        group_menus.opening(&NodeKey::Menu(GroupMenuTopic::Hardware)),
        NodeOpening::Closed
    );
}

#[test]
fn a_group_opens_while_its_submenu_is_open() {
    let gamepad = IndicatorGroupIdentity::sole(IndicatorGroupFamily::Gamepad);
    let mut group_menus = menus_showing(GroupMenuTopic::Gaming);
    assert_eq!(
        group_menus.opening(&NodeKey::Group(gamepad.clone())),
        NodeOpening::Closed
    );
    group_menus.inspection.perform(
        GroupMenuTopic::Gaming,
        NestedMenuAction::Opened(vec![NodeKey::Group(gamepad.clone())]),
    );
    assert_eq!(
        group_menus.opening(&NodeKey::Group(gamepad)),
        NodeOpening::Opened
    );
}
