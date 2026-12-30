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
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    indicator_group_key::IndicatorGroupFamily, menu_handles::menu_labels::MenuLabel,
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

fn with_alike_groups_merged(
    mut merged: Vec<ListedGroup>,
    group: ListedGroup,
    menu_glyph: IconGlyph,
) -> Vec<ListedGroup> {
    match merged
        .iter_mut()
        .find(|listed| listed.family == group.family && listed.indicators == group.indicators)
    {
        Some(alike) => {
            group.family.title().clone_into(&mut alike.title);
            if alike.glyph != group.glyph {
                alike.glyph = menu_glyph;
            }
        }
        None => merged.push(group),
    }
    merged
}

fn filled_groups(
    groups: Vec<ListedGroup>,
    menu_glyph: IconGlyph,
) -> Result<Vec<ListedGroup>, MenuListingError> {
    let (empty, filled): (Vec<_>, Vec<_>) = groups
        .into_iter()
        .partition(|group| group.indicators.is_empty());
    match empty
        .into_iter()
        .filter(|group| group.family != FAMILY_WITHOUT_INDICATORS)
        .find(|group| filled.iter().all(|listed| listed.family != group.family))
    {
        Some(group) => Err(MenuListingError::EmptyGroup(group.title)),
        None => Ok(filled.into_iter().fold(Vec::new(), |merged, group| {
            with_alike_groups_merged(merged, group, menu_glyph)
        })),
    }
}

fn menus_without_readings() -> Result<Vec<ListedMenu>, MenuListingError> {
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
    menus_without_readings()?
        .into_iter()
        .filter(|menu| !menu.groups.is_empty())
        .map(|menu| {
            Ok(ListedMenu {
                groups: filled_groups(menu.groups, MenuLabel::from(menu.path).glyph.into())?,
                ..menu
            })
        })
        .collect()
}

#[cfg(test)]
mod menu_path_tests {
    use std::collections::BTreeSet;

    use sottomano_surfaces::menu_handles::menu_paths::MenuPath;

    use super::menus_without_readings;

    #[test]
    fn every_hinted_menu_is_held_by_its_zone() {
        let held_menus: BTreeSet<MenuPath> = menus_without_readings()
            .unwrap()
            .into_iter()
            .map(|menu| menu.path)
            .collect();
        ('A'..='Z').for_each(|letter| {
            if let Ok(menu) = MenuPath::try_from(letter) {
                assert!(held_menus.contains(&menu), "{menu:?} is held by no zone");
            }
        });
    }
}
