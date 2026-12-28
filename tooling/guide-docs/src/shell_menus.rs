use std::path::Path;

use sottomano_compositor_model::{
    compositor_backend::CompositorBackend, compositor_styling_model::CompositorStylingFacts,
};
use sottomano_compositors::compositor_connection::{
    CompositorBackendConsumer, consumed_compiled_in_compositor,
};
use sottomano_panel_menus::panel_menus::PanelMenus;
use sottomano_panel_nodes::group_indicators::node_tree::{ListedGroup, ListedMenu};
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_key::IndicatorGroupFamily,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::{Config, secrets::SecretPaths};

const DOCUMENTED_COMPOSITOR: &str = "niri";
const FAMILY_WITHOUT_INDICATORS: IndicatorGroupFamily = IndicatorGroupFamily::HomeAssistant;
const UNREAD_CONFIG_HOME: &str = "/unread-config-home";

#[derive(Debug, thiserror::Error)]
pub enum MenuListingError {
    #[error("the generator is built without {DOCUMENTED_COMPOSITOR} support")]
    CompositorMissing,
    #[error("the group `{0}` lists no indicators")]
    EmptyGroup(String),
}

struct StylingFactsOfBackend;

impl CompositorBackendConsumer for StylingFactsOfBackend {
    type Outcome = CompositorStylingFacts;

    fn consume_backend<Backend: CompositorBackend>(
        self,
        backend: Backend,
    ) -> CompositorStylingFacts {
        CompositorStylingFacts::from(&backend)
    }
}

fn with_alike_groups_merged(mut merged: Vec<ListedGroup>, group: ListedGroup) -> Vec<ListedGroup> {
    match merged
        .iter_mut()
        .find(|listed| listed.family == group.family && listed.indicators == group.indicators)
    {
        Some(alike) => group.family.title().clone_into(&mut alike.title),
        None => merged.push(group),
    }
    merged
}

fn filled_groups(groups: Vec<ListedGroup>) -> Result<Vec<ListedGroup>, MenuListingError> {
    let (empty, filled): (Vec<_>, Vec<_>) = groups
        .into_iter()
        .partition(|group| group.indicators.is_empty());
    match empty
        .into_iter()
        .filter(|group| group.family != FAMILY_WITHOUT_INDICATORS)
        .find(|group| filled.iter().all(|listed| listed.family != group.family))
    {
        Some(group) => Err(MenuListingError::EmptyGroup(group.title)),
        None => Ok(filled
            .into_iter()
            .fold(Vec::new(), with_alike_groups_merged)),
    }
}

fn unfed_menus() -> Result<Vec<ListedMenu>, MenuListingError> {
    let mut config = Config::default();
    config.calendar.other_time_zones.clear();
    let styling_facts =
        consumed_compiled_in_compositor(DOCUMENTED_COMPOSITOR, StylingFactsOfBackend)
            .ok_or(MenuListingError::CompositorMissing)?;
    Ok(PanelMenus::new(
        &config,
        &SecretPaths::default(),
        CompositorRulesFile::new(Path::new(UNREAD_CONFIG_HOME), styling_facts),
        Clock::real(),
    )
    .listed_menus())
}

pub fn shell_menus() -> Result<Vec<ListedMenu>, MenuListingError> {
    unfed_menus()?
        .into_iter()
        .filter(|menu| !menu.groups.is_empty())
        .map(|menu| {
            Ok(ListedMenu {
                groups: filled_groups(menu.groups)?,
                ..menu
            })
        })
        .collect()
}

#[cfg(test)]
mod menu_key_tests {
    use std::collections::BTreeSet;

    use sottomano_surfaces::menu_handles::{
        group_menu_topic::{GroupMenuTopic, UnhintedLetter},
        zone_menu_keys::PanelMenuKey,
    };

    use super::unfed_menus;

    #[test]
    fn every_menu_key_opens_a_menu_of_its_zone() {
        let hinted_keys: BTreeSet<PanelMenuKey> = ('A'..='Z')
            .filter_map(|letter| match GroupMenuTopic::try_from(letter) {
                Ok(topic) => Some(PanelMenuKey::from(topic)),
                Err(UnhintedLetter { .. }) => None,
            })
            .collect();
        let listed_keys: BTreeSet<PanelMenuKey> = unfed_menus()
            .unwrap()
            .into_iter()
            .map(|menu| menu.key)
            .collect();
        assert_eq!(listed_keys, hinted_keys);
    }
}
