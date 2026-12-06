use std::cmp::Reverse;

use chrono::Locale;
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::steam_client_files::{
    steam_app_kinds::SteamLibraryRole,
    steam_app_manifests::InstalledSteamApp,
    steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
};

use super::{
    LibraryEntry, SteamToolsGroupNode, entries_in_role, install_size_indicator::size_text,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::ReadoutLabel,
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub(super) fn steam_tool_indicator<'library>(
    installed_app: &'library InstalledSteamApp,
    folder_usage: &'library SteamLibraryFolderUsage,
    locale: Locale,
) -> GroupIndicator<'library> {
    GroupIndicator::glyph_only(
        installed_app.name.clone(),
        Phosphor::Wrench(Weight::Regular).into(),
    )
    .with_label(ReadoutLabel::Labeled(size_text(
        installed_app.size_on_disk_bytes,
        locale,
    )))
    .with_hover_card(Box::new(move |_| {
        vec![Section::new(
            "Installed",
            dictionary_table([
                LabeledValue::new(
                    "Folder",
                    installed_app.install_directory.display().to_string(),
                ),
                LabeledValue::new(
                    "Free on its drive",
                    size_text(folder_usage.free_bytes, locale),
                ),
                LabeledValue::new("App id", installed_app.app_id.number.to_string()),
            ]),
        )]
    }))
}

pub(super) fn tools_summary_indicator<'library>(
    tools_bytes: u64,
    tool_count: usize,
    locale: Locale,
) -> GroupIndicator<'library> {
    GroupIndicator::glyph_only("Steam tools", Phosphor::Wrench(Weight::Regular).into()).with_label(
        ReadoutLabel::Labeled(format!(
            "{}, {tool_count} tools",
            size_text(tools_bytes, locale)
        )),
    )
}

pub(super) fn sorted_tools(library_usage: &SteamLibraryUsage) -> Vec<LibraryEntry<'_>> {
    let mut tools: Vec<LibraryEntry<'_>> =
        entries_in_role(library_usage, SteamLibraryRole::Tooling).collect();
    tools.sort_by_key(|entry| Reverse(entry.installed_app.size_on_disk_bytes));
    tools
}

pub struct SteamToolRow<'model> {
    pub group: SteamToolsGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SteamToolRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
