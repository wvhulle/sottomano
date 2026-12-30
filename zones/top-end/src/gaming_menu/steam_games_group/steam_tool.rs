use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::steam_library_indicators::SteamAppKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::steam_client_files::{
    steam_app_manifests::InstalledSteamApp, steam_library_usage::SteamLibraryFolderUsage,
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::{SteamLibraryReading, installed_entry},
    install_size::size_text,
    steam_tools::SteamTools,
};

fn tool_section(
    installed_app: &InstalledSteamApp,
    folder_usage: &SteamLibraryFolderUsage,
    config: &Config,
) -> SectionBody {
    let locale = config.calendar.locale;
    SectionBody::from(dictionary_table([
        LabeledValue::new(
            "Folder",
            installed_app.install_directory.display().to_string(),
        ),
        LabeledValue::new(
            "Free on its drive",
            size_text(folder_usage.free_bytes, locale),
        ),
        LabeledValue::new("App id", installed_app.app_id.number.to_string()),
    ]))
}

pub struct SteamTool {
    pub state: ChildState,
    pub app: SteamAppKey,
    pub sections: BTreeMap<SteamToolSection, SectionNode<SteamTool>>,
}

impl SteamTool {
    pub(crate) fn listed_sections() -> BTreeMap<SteamToolSection, SectionNode<SteamTool>> {
        BTreeMap::from([(
            SteamToolSection::Installed,
            SectionNode::<SteamTool>::listed("Installed", |node, library, config, _clock| {
                library.titled_section("Installed", |_| {
                    match installed_entry(library, node.app.app_id) {
                        Some(entry) => {
                            tool_section(entry.installed_app, entry.folder_usage, config)
                        }
                        None => SectionBody::from(dictionary_table([])),
                    }
                })
            }),
        )])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SteamToolSection {
    Installed,
}

impl From<SteamAppKey> for SteamTool {
    fn from(app: SteamAppKey) -> Self {
        Self {
            state: ChildState::default(),
            app,
            sections: Self::listed_sections(),
        }
    }
}

impl Display for SteamTool {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.app.fmt(formatter)
    }
}

impl Index<SteamToolSection> for SteamTool {
    type Output = SectionNode<SteamTool>;

    fn index(&self, section: SteamToolSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SteamTool {
    type ChildKey = SteamToolSection;
    type Child = SectionNode<SteamTool>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent SteamLibraryReading;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = SteamToolSection> {
        self.sections.keys().copied()
    }
}

impl SteamTool {
    pub(super) fn discovered_glyph() -> IconGlyph {
        Phosphor::Wrench(Weight::Regular).into()
    }
}

impl IndicatorNode<SteamTools> for SteamTool {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn value<'node>(
        &'node self,
        input: &'node SteamLibraryReading,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        match installed_entry(input, self.app.app_id) {
            Some(entry) => ControlledValue::Uncontrolled(
                panel_text(
                    &config.theme.font,
                    size_text(
                        entry.installed_app.size_on_disk_bytes,
                        config.calendar.locale,
                    ),
                )
                .into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
