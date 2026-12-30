use corredo::popovers::{IconColumn, MenuRowLayout};
use sottomano_panel_nodes::group_menus::{
    group_menu_presentation::EmptyGroupListing, group_menu_state::NodeStates,
};
use sottomano_surfaces::{
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{
        menu_paths::{BottomMenuPath, MenuPath, TopMenuPath},
        zone_menu_keys::{BottomEndMenuKey, TopStartMenuKey},
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{MenuSeed, ShowcasedMenus};
use crate::showcase_program::booting_clock;

fn menu_families_without_readings(
    topic: MenuPath,
    families: Vec<IndicatorGroupFamily>,
    group_menus: &NodeStates,
) -> Vec<IndicatorGroupFamily> {
    let config = Config::default();
    let clock = booting_clock();
    ShowcasedMenus::seeded(
        MenuSeed {
            topic,
            position: Position::Top,
            families,
            messages: Vec::new(),
        },
        &config,
        clock,
    )
    .cascade_groups(
        &config,
        group_menus,
        clock,
        MenuRowLayout::in_panel(IconColumn::Reserved),
        &[],
    )
    .iter()
    .map(|group| IndicatorGroupFamily::from(&group.path))
    .collect()
}

fn podman_families_without_readings(group_menus: &NodeStates) -> Vec<IndicatorGroupFamily> {
    menu_families_without_readings(
        MenuPath::Bottom(BottomMenuPath::End(BottomEndMenuKey::Virtualization)),
        vec![IndicatorGroupFamily::PodmanEngines],
        group_menus,
    )
}

#[test]
fn a_group_without_indicators_stays_out_of_the_menu_by_default() {
    assert!(podman_families_without_readings(&NodeStates::default()).is_empty());
}

#[test]
fn showing_empty_groups_lists_a_group_without_indicators() {
    let mut group_menus = NodeStates::default();
    group_menus.empty_group_listing = EmptyGroupListing::Shown;
    assert_eq!(
        podman_families_without_readings(&group_menus),
        [IndicatorGroupFamily::PodmanEngines]
    );
}

#[test]
fn a_group_with_unread_indicators_is_not_empty() {
    assert_eq!(
        menu_families_without_readings(
            MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::Hardware)),
            vec![IndicatorGroupFamily::Compute],
            &NodeStates::default(),
        ),
        [IndicatorGroupFamily::Compute]
    );
}
