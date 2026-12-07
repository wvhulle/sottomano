use std::cmp::Reverse;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::{
    steam_app_kinds::SteamLibraryRole,
    steam_app_manifests::InstalledSteamApp,
    steam_library_usage::{SteamLibraryFolderUsage, SteamLibraryUsage},
};
use sottomano_toml_config::Config;

use super::{LibraryEntry, entries_in_role, install_size::size_text};
use crate::{
    bottom_end_zone::session_menu::RowSelection,
    group_indicators::node_tree::{
        CardedNode, GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PinState, PlacedReading, RestoredStates,
    },
};

pub(super) fn sorted_tools(library_usage: &SteamLibraryUsage) -> Vec<LibraryEntry<'_>> {
    let mut tools: Vec<LibraryEntry<'_>> =
        entries_in_role(library_usage, SteamLibraryRole::Tooling).collect();
    tools.sort_by_key(|entry| Reverse(entry.installed_app.size_on_disk_bytes));
    tools
}

fn tool_sections(
    installed_app: &InstalledSteamApp,
    folder_usage: &SteamLibraryFolderUsage,
    config: &Config,
) -> Vec<Section> {
    let locale = config.calendar.locale;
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
}

fn wrench_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Wrench(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

pub struct SteamToolRow {
    pub app_name: String,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct ToolRowInput<'input> {
    pub installed_app: &'input InstalledSteamApp,
    pub folder_usage: &'input SteamLibraryFolderUsage,
    pub place: NodePlace,
}

impl PanelNode for SteamToolRow {
    type Message = NodeStateMessage;
    type Input<'input> = ToolRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ToolRowInput<'node>,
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

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| wrench_view(config))
                    .value(value_view(config, input.installed_app))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(wrench_view(config))
                .value(value_view(config, input.installed_app))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.installed_app),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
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
        input: ToolRowInput<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(tool_sections(
            input.installed_app,
            input.folder_usage,
            config,
        ))
    }
}

pub struct SteamTools {
    pub tool_rows: Vec<SteamToolRow>,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamToolsMessage {
    Tool(String, NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SteamToolsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SteamToolsMessage::State(message)
    }
}

impl Default for SteamTools {
    fn default() -> Self {
        Self {
            tool_rows: Vec::new(),
            stored: RestoredStates::Unrestored,
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::SteamTools,
            )),
        }
    }
}

impl SteamTools {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SteamTools.title())
    }

    fn summary_text(config: &Config, library_usage: &SteamLibraryUsage) -> String {
        let tools = sorted_tools(library_usage);
        let tools_bytes = tools
            .iter()
            .map(|entry| entry.installed_app.size_on_disk_bytes)
            .sum();
        format!(
            "{}, {} tools",
            size_text(tools_bytes, config.calendar.locale),
            tools.len()
        )
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        library_usage: &'node SteamLibraryUsage,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamToolsMessage>> {
        self.placed_rows(
            config,
            clock,
            library_usage,
            NodePlace::MenuRow(layout),
            RowSelection::Listed,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        library_usage: &'node SteamLibraryUsage,
        place: NodePlace,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, SteamToolsMessage>) -> Placed,
    ) -> Vec<Placed> {
        sorted_tools(library_usage)
            .into_iter()
            .filter_map(|entry| {
                let app_name = entry.installed_app.name.clone();
                let tool_row = self.tool_rows.iter().find(|tool_row| {
                    tool_row.app_name == app_name
                        && selection.admits(tool_row.state.effective_pin())
                })?;
                Some(placed(
                    &tool_row.state,
                    tool_row
                        .view(
                            config,
                            clock,
                            ToolRowInput {
                                installed_app: entry.installed_app,
                                folder_usage: entry.folder_usage,
                                place,
                            },
                        )
                        .map(move |message| SteamToolsMessage::Tool(app_name.clone(), message)),
                ))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        library_usage: &SteamLibraryUsage,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let tools = sorted_tools(library_usage);
        let Some(entry) = tools
            .iter()
            .find(|entry| NodeName::Named(entry.installed_app.name.clone().into()) == *row)
        else {
            return None;
        };
        let tool_row = self
            .tool_rows
            .iter()
            .find(|tool_row| tool_row.app_name == entry.installed_app.name)?;
        Some(tool_row.hover_card(
            config,
            clock,
            ToolRowInput {
                installed_app: entry.installed_app,
                folder_usage: entry.folder_usage,
                place: NodePlace::PanelItem,
            },
        ))
    }

    pub fn reconcile_rows(&mut self, library_usage: &SteamLibraryUsage) {
        let app_names: Vec<String> = sorted_tools(library_usage)
            .iter()
            .map(|entry| entry.installed_app.name.clone())
            .collect();
        self.tool_rows
            .retain(|tool_row| app_names.contains(&tool_row.app_name));
        app_names.into_iter().for_each(|app_name| {
            if self
                .tool_rows
                .iter()
                .any(|tool_row| tool_row.app_name == app_name)
            {
                return;
            }
            let mut state =
                IndicatorState::from(self.state.row_key(NodeName::Named(app_name.clone().into())));
            self.stored.prepare(&mut state, &self.state.setting());
            self.tool_rows.push(SteamToolRow { app_name, state });
        });
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamToolsMessage> {
        NodeAction::Batch(
            self.tool_rows
                .iter_mut()
                .map(|tool_row| {
                    let app_name = tool_row.app_name.clone();
                    tool_row
                        .update(message.clone(), config, clock)
                        .map(move |message| SteamToolsMessage::Tool(app_name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for SteamTools {
    type Message = SteamToolsMessage;
    type Input<'input> = PlacedReading<'input, SteamLibraryUsage>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, SteamLibraryUsage>,
    ) -> Element<'node, SteamToolsMessage> {
        let summary = panel_text(
            &config.theme.font,
            Self::summary_text(config, input.reading),
        );
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| wrench_view(config))
                    .value(summary)
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(wrench_view(config))
                        .value(summary.into())
                        .group_view(&self.state, config)
                });
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    input.reading,
                    input.place,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            NodePlace::Handle(_) => row![wrench_view(config), summary]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: SteamToolsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamToolsMessage> {
        match message {
            SteamToolsMessage::Tool(app_name, message) => {
                let Some(tool_row) = self
                    .tool_rows
                    .iter_mut()
                    .find(|tool_row| tool_row.app_name == app_name)
                else {
                    return NodeAction::None;
                };
                tool_row
                    .update(message, config, clock)
                    .map(move |message| SteamToolsMessage::Tool(app_name.clone(), message))
            }
            SteamToolsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.stored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            SteamToolsMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }
}
