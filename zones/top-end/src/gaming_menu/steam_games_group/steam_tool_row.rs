use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::{
    steam_app_manifests::InstalledSteamApp,
    steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsageSource},
};
use sottomano_toml_config::Config;

use super::{install_size::size_text, steam_tools::wrench_view};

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

pub struct SteamToolRow {
    pub app_name: String,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct ToolRowFromParent<'parent> {
    pub installed_app: &'parent InstalledSteamApp,
    pub folder_usage: &'parent SteamLibraryFolderUsage,
    pub library: &'parent LatestSourceValue<SteamLibraryUsageSource>,
}

impl PanelNode for SteamToolRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ToolRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &Config,
            installed_app: &InstalledSteamApp,
        ) -> Element<'node, NodeStateMessage> {
            panel_text(
                &config.theme.font,
                size_text(installed_app.size_on_disk_bytes, config.calendar.locale),
            )
            .into()
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| wrench_view(config))
                    .value(value_view(config, from_parent.installed_app))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(wrench_view(config))
                .value(value_view(config, from_parent.installed_app))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent.installed_app),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for SteamToolRow {
    fn name(&self) -> NodeName {
        NodeName::Named(self.app_name.clone().into())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([from_parent
            .library
            .titled_section("Installed", |_| {
                tool_section(from_parent.installed_app, from_parent.folder_usage, config)
            })])
    }
}
