use std::{collections::BTreeSet, hash::Hasher as _, rc::Rc};

use corredo::popovers::NestedMenuAction;
use iced::{
    Element, Subscription,
    advanced::subscription::{Hasher, Recipe, into_recipes},
    widget::Space,
};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    hover_cards::hover_card_body::{
        Section, SectionWidget, hover_card_source_delivery::SourceDelivery,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode, live_alerts, live_sources,
    section_node::section_source,
};
use crate::{
    group_indicators::{group_indicator::SectionSources, indicator_group_content::GroupEvent},
    group_menus::group_menu_state::{GroupMenuState, GroupMenuTopic, OpenGroupMenu},
    panel_menus::{
        agenda_menu::clock_group::{ClockMessage, local_time_indicator::LocalTime},
        menu_routing::PanelMenusMessage,
    },
};

#[derive(Clone, Copy)]
enum DeclaredSource {
    Nothing,
    LocalTime,
}

struct FixtureNode {
    key: NodeKey,
    severity: Severity,
    declared_source: DeclaredSource,
    children: Vec<FixtureNode>,
}

impl PanelNode<'static> for FixtureNode {
    type Child = FixtureNode;

    fn key(&self) -> NodeKey {
        self.key.clone()
    }

    fn sources(&self, _clock: Clock) -> Subscription<PanelMenusMessage> {
        match self.declared_source {
            DeclaredSource::Nothing => Subscription::none(),
            DeclaredSource::LocalTime => snapshot_subscription::<LocalTime>(())
                .map(ClockMessage::Time)
                .map(PanelMenusMessage::from),
        }
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts {
            severity: self.severity,
            ..NodeAlerts::default()
        }
    }

    fn children(&self, _clock: Clock) -> Vec<FixtureNode> {
        self.children
            .iter()
            .map(|child| FixtureNode {
                key: child.key.clone(),
                severity: child.severity,
                declared_source: child.declared_source,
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
        declared_source: DeclaredSource::Nothing,
        children: vec![FixtureNode {
            key: NodeKey::Group(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Gamepad)),
            severity: Severity::Critical,
            declared_source: DeclaredSource::Nothing,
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

fn recipe_identity(recipe: &dyn Recipe<Output = PanelMenusMessage>) -> u64 {
    let mut hasher = Hasher::default();
    recipe.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn two_nodes_declaring_one_source_share_its_subscription() {
    let menu_reading_the_clock = FixtureNode {
        key: NodeKey::Menu(GroupMenuTopic::Agenda),
        severity: Severity::Normal,
        declared_source: DeclaredSource::LocalTime,
        children: vec![FixtureNode {
            key: NodeKey::Group(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Clock)),
            severity: Severity::Normal,
            declared_source: DeclaredSource::LocalTime,
            children: Vec::new(),
        }],
    };
    let recipes = into_recipes(live_sources(
        &menu_reading_the_clock,
        &menus_showing(GroupMenuTopic::Agenda),
        Clock::real(),
    ));
    let identities: BTreeSet<u64> = recipes
        .iter()
        .map(|recipe| recipe_identity(recipe.as_ref()))
        .collect();
    assert_eq!(recipes.len(), 2);
    assert_eq!(identities.len(), 1);
}

#[test]
fn a_section_runs_the_source_of_the_snapshot_it_shows() {
    let local_time_sources: SectionSources<'static> = Rc::new(|source_name, _| {
        if source_name == <LocalTime as SnapshotSource>::NAME {
            snapshot_subscription::<LocalTime>(())
                .map(ClockMessage::Time)
                .map(PanelMenusMessage::from)
        } else {
            Subscription::none()
        }
    });
    let config = Config::default();
    let shown_section = Section::source_state::<LocalTime>(SourceDelivery::Loading, String::new());
    let local_section = Section::new("Notes", SectionWidget::paragraph(String::new()));
    let recipes_of = |section: &Section| {
        into_recipes(section_source(
            &section.source,
            &local_time_sources,
            &config,
        ))
        .len()
    };
    assert_eq!(recipes_of(&shown_section), 1);
    assert_eq!(recipes_of(&local_section), 0);
}
