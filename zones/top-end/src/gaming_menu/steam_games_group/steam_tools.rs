use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, ListedIndicator, NodeAction, NodeGestures,
    NodeStateMessage, Presence, panel_node::PanelNode, replace_indicators,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::steam_library_indicators::SteamAppKey,
    menu_handles::menu_group_keys::GamingGroupKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::steam_client_files::{
    steam_app_kinds::SteamLibraryRole, steam_library_usage::SteamLibraryUsage,
};
use sottomano_toml_config::Config;

use super::{
    super::steam_library_entries::{SteamLibraryReading, entries_in_role},
    install_size::size_text,
    steam_tool::SteamTool,
};
use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};

pub(super) fn wrench_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Wrench(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

pub struct SteamTools {
    pub indicators: BTreeMap<SteamAppKey, Box<dyn IndicatorNode<SteamTools>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamToolsMessage {
    Indicator(KeyedChildEvent<SteamAppKey, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<SteamAppKey, Infallible>> for SteamToolsMessage {
    fn from(event: KeyedChildEvent<SteamAppKey, Infallible>) -> Self {
        SteamToolsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for SteamToolsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SteamToolsMessage::State(message)
    }
}

impl Index<SteamAppKey> for SteamTools {
    type Output = dyn IndicatorNode<SteamTools>;

    fn index(&self, key: SteamAppKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for SteamTools {
    type ChildKey = SteamAppKey;
    type Child = dyn IndicatorNode<SteamTools>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent SteamLibraryReading;
    type Message = SteamToolsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamAppKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for SteamTools {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamTools.title())
    }
}

impl Default for SteamTools {
    fn default() -> Self {
        Self {
            indicators: BTreeMap::new(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::SteamTools)),
        }
    }
}

impl SteamTools {
    fn summary_text(config: &Config, library_usage: &SteamLibraryUsage) -> String {
        let tools_bytes = entries_in_role(library_usage, SteamLibraryRole::Tooling)
            .map(|entry| entry.installed_app.size_on_disk_bytes)
            .sum();
        format!(
            "{}, {} tools",
            size_text(tools_bytes, config.calendar.locale),
            entries_in_role(library_usage, SteamLibraryRole::Tooling).count()
        )
    }
}

impl GroupNode for SteamTools {
    type Parent = GamingMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![ListedIndicator::discovered(
            "Each Steam tool",
            SteamTool::listed_sections(),
        )]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, _input: GamingInput<'_>) -> Presence {
        if self.indicators.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn child_input<'node>(&'node self, input: GamingInput<'node>) -> &'node SteamLibraryReading {
        &input.readings.library_usage
    }

    fn headline<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let library = &input.readings.library_usage;
        let value = match library.get() {
            Some(library_usage) => HeadlineValue::Shown(
                panel_text(
                    &config.theme.font,
                    Self::summary_text(config, library_usage),
                )
                .into(),
            ),
            None => HeadlineValue::Absent,
        };
        GroupHeadline {
            title: self.to_string(),
            icon: wrench_view(config),
            value,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: SteamToolsMessage,
        _input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SteamToolsMessage> {
        match message {
            SteamToolsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => Self::indicator_state_changed(&mut self.indicators, key, message, &self.state),
            SteamToolsMessage::State(message) => {
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: GamingInput<'_>,
        _config: &Config,
    ) -> Subscription<SteamToolsMessage> {
        Subscription::none()
    }

    fn parent_reading_changed(
        &mut self,
        input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SteamToolsMessage> {
        let tools = input
            .readings
            .library_usage
            .get()
            .into_iter()
            .flat_map(|library_usage| entries_in_role(library_usage, SteamLibraryRole::Tooling))
            .map(|entry| SteamAppKey::from(entry.installed_app))
            .map(|app| (app.clone(), SteamTool::from(app)))
            .collect();
        replace_indicators(&mut self.indicators, tools, &self.state);
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, SteamToolsMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, SteamToolsMessage>) -> Self {
        GamingMenuMessage::SteamTools(keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for SteamToolsMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::SteamTools(message) => Ok(message),
            other => Err(other),
        }
    }
}
