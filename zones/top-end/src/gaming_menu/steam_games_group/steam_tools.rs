use std::cmp::Reverse;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, RestoredStates,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::steam_client_files::{
    steam_app_kinds::SteamLibraryRole,
    steam_library_usage::{SteamLibraryUsage, SteamLibraryUsageSource},
};
use sottomano_toml_config::Config;

use super::{
    LibraryEntry, entries_in_role,
    install_size::size_text,
    steam_tool_row::{SteamToolRow, ToolRowFromParent},
};

pub(super) fn sorted_tools(library_usage: &SteamLibraryUsage) -> Vec<LibraryEntry<'_>> {
    let mut tools: Vec<LibraryEntry<'_>> =
        entries_in_role(library_usage, SteamLibraryRole::Tooling).collect();
    tools.sort_by_key(|entry| Reverse(entry.installed_app.size_on_disk_bytes));
    tools
}

pub(super) fn wrench_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Wrench(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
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

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        library: &'node LatestSourceValue<SteamLibraryUsageSource>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamToolsMessage>> {
        self.placed_rows(
            config,
            clock,
            library,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        library: &'node LatestSourceValue<SteamLibraryUsageSource>,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, SteamToolsMessage>) -> Placed,
    ) -> Vec<Placed> {
        let Some(library_usage) = library.get() else {
            return Vec::new();
        };
        sorted_tools(library_usage)
            .into_iter()
            .filter_map(|entry| {
                let app_name = entry.installed_app.name.clone();
                let tool_row = self.tool_rows.iter().find(|tool_row| {
                    tool_row.app_name == app_name
                        && selection.admits(tool_row.state.effective_pin(&self.state))
                })?;
                Some(placed(
                    &tool_row.state,
                    tool_row
                        .view(
                            config,
                            clock,
                            place,
                            ToolRowFromParent {
                                installed_app: entry.installed_app,
                                folder_usage: entry.folder_usage,
                                library,
                            },
                            &self.state,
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
        library: &LatestSourceValue<SteamLibraryUsageSource>,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let tools = sorted_tools(library.get()?);
        let entry = tools
            .iter()
            .find(|entry| NodeName::Named(entry.installed_app.name.clone().into()) == *row)?;
        let tool_row = self
            .tool_rows
            .iter()
            .find(|tool_row| tool_row.app_name == entry.installed_app.name)?;
        Some(tool_row.hover_card(
            config,
            clock,
            ToolRowFromParent {
                installed_app: entry.installed_app,
                folder_usage: entry.folder_usage,
                library,
            },
            &self.state,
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
            let mut state = IndicatorState::from(
                self.state
                    .row_key(&NodeName::Named(app_name.clone().into())),
            );
            self.stored.prepare(&mut state);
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
                        .update(message.clone(), config, clock, &self.state)
                        .map(move |message| SteamToolsMessage::Tool(app_name.clone(), message))
                })
                .collect(),
        )
    }
}

impl PanelNode for SteamTools {
    type Message = SteamToolsMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<SteamLibraryUsageSource>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SteamToolsMessage> {
        let summary_text = from_parent.get().map_or_else(String::new, |library_usage| {
            Self::summary_text(config, library_usage)
        });
        let summary = panel_text(&config.theme.font, summary_text);
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| wrench_view(config))
                    .value(summary)
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(wrench_view(config))
                        .value(summary.into())
                        .group_view(&self.state, config)
                });
                Row::with_children(headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    from_parent,
                    placement,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![wrench_view(config), summary]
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
        _parent_state: Self::ParentState<'_>,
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
                    .update(message, config, clock, &self.state)
                    .map(move |message| SteamToolsMessage::Tool(app_name.clone(), message))
            }
            SteamToolsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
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
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
