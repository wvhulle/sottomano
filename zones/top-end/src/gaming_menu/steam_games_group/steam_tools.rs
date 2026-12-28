use std::{
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, Presence,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::steam_library_indicators::SteamAppKey,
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

pub(super) fn wrench_view<'node, Message: 'node>(config: &Config) -> Element<'node, Message> {
    IconGlyph::from(Phosphor::Wrench(Weight::Regular))
        .view(config.theme.font.icon_size_px, text_color)
}

pub struct SteamTools {
    pub indicators: ChildNodes<SteamTools>,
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
        &self.indicators[key]
    }
}

impl PanelNode for SteamTools {
    type ChildKey = SteamAppKey;
    type Child = dyn IndicatorNode<SteamTools>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent SteamLibraryReading;
    type Message = SteamToolsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamAppKey> {
        self.indicators.entries.keys().cloned()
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
            indicators: ChildNodes::default(),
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

    #[must_use]
    pub fn presence(&self) -> Presence {
        if self.indicators.entries.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        library: &'node SteamLibraryReading,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamToolsMessage>> {
        self.indicators
            .menu_rows(library, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        library: &'node SteamLibraryReading,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SteamToolsMessage> {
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
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: wrench_view(config),
                value,
                gestures: NodeGestures::default(),
            },
            library,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        library: &SteamLibraryReading,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        self.indicators.named_card(row, library, config, clock)
    }

    pub fn reconcile_tools(&mut self, library_usage: &SteamLibraryUsage) {
        let apps: Vec<SteamAppKey> = entries_in_role(library_usage, SteamLibraryRole::Tooling)
            .map(|entry| SteamAppKey::from(entry.installed_app))
            .collect();
        self.indicators
            .entries
            .retain(|app, _entry| apps.contains(app));
        apps.into_iter().for_each(|app| {
            self.indicators
                .renew_quiet(&self.state, app.clone(), SteamTool::from(app));
        });
    }

    pub fn update(&mut self, message: SteamToolsMessage) -> NodeAction<SteamToolsMessage> {
        match message {
            SteamToolsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            SteamToolsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
