use std::cmp::Reverse;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::steam_client_files::{
    steam_app_kinds::SteamLibraryRole,
    steam_app_manifests::InstalledSteamApp,
    steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
};
use sottomano_toml_config::Config;

use super::{SteamGamesInteraction, SteamGamesMessage};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::gaming_menu::steam_games_group::{
        LibraryEntry, entries_in_role, install_size::size_text,
    },
};

pub(super) fn sorted_tools(library_usage: &SteamLibraryUsage) -> Vec<LibraryEntry<'_>> {
    let mut tools: Vec<LibraryEntry<'_>> =
        entries_in_role(library_usage, SteamLibraryRole::Tooling).collect();
    tools.sort_by_key(|entry| Reverse(entry.installed_app.size_on_disk_bytes));
    tools
}

pub struct SteamTool<'model> {
    pub installed_app: &'model InstalledSteamApp,
    pub folder_usage: &'model SteamLibraryFolderUsage,
}

impl<'model> PanelNode<'model> for SteamTool<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.installed_app.name.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Wrench(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<Section> {
        let locale = config.calendar.locale;
        let installed_app = self.installed_app;
        vec![Section::new(
            "Installed",
            dictionary_table([
                LabeledValue::new(
                    "Folder",
                    installed_app.install_directory.display().to_string(),
                ),
                LabeledValue::new(
                    "Free on its drive",
                    size_text(self.folder_usage.free_bytes, locale),
                ),
                LabeledValue::new("App id", installed_app.app_id.number.to_string()),
            ]),
        )]
    }
}

impl<'model> Indicator<'model> for SteamTool<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(size_text(
                self.installed_app.size_on_disk_bytes,
                config.calendar.locale,
            )),
            ..IndicatorReadout::default()
        }
    }
}

pub struct ToolsSummary {
    pub tools_bytes: u64,
    pub tool_count: usize,
}

impl PanelNode<'_> for ToolsSummary {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Steam tools")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Wrench(Weight::Regular).into())
    }
}

impl<'model> Indicator<'model> for ToolsSummary {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{}, {} tools",
                size_text(self.tools_bytes, config.calendar.locale),
                self.tool_count
            )),
            ..IndicatorReadout::default()
        }
    }
}
