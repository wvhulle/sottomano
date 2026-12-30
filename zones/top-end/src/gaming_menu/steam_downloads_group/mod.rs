use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, KeyedGroupMessage, ListedIndicator, group_state_changed, indicator_state_changed,
};
use sottomano_surfaces::{
    glyph_icons::icon_glyph::IconGlyph, menu_handles::menu_group_keys::GamingGroupKey,
};

use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};
mod download_entry;
mod download_rate;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{press_actions::MouseGesture, theming::text_color};
use iced::Subscription;
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, DrawPlacement, GestureResponse, GroupHeadline, GroupState,
    HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
    Presence, PressStates,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::steam_library_indicators::{SteamAppKey, SteamDownloadIndicatorKey},
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::steam_client_files::steam_content_activity::{
    SteamContentActivity, SteamContentActivitySource, SteamContentEntry,
};
use sottomano_toml_config::Config;

use self::{
    download_entry::{DownloadEntry, entry_app},
    download_rate::{DownloadRate, HiddenDownloads},
};

const SHOWN_WAITING_ENTRIES: usize = 4;

pub type ContentActivityReading = LatestSourceValue<SteamContentActivitySource>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamDownloadActivity {
    Downloading,
    Quiet,
}

pub fn download_activity(content_activity: &ContentActivityReading) -> SteamDownloadActivity {
    content_activity
        .get()
        .map_or(SteamDownloadActivity::Quiet, SteamDownloadActivity::from)
}

impl From<&SteamContentActivity> for SteamDownloadActivity {
    fn from(activity: &SteamContentActivity) -> Self {
        if activity
            .entries
            .iter()
            .any(|entry| matches!(entry, SteamContentEntry::Downloading(_)))
        {
            SteamDownloadActivity::Downloading
        } else {
            SteamDownloadActivity::Quiet
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OpenDownloads;

pub struct SteamDownloadsGroup {
    pub indicators:
        BTreeMap<SteamDownloadIndicatorKey, Box<dyn IndicatorNode<SteamDownloadsGroup>>>,
    pub press_states: PressStates<SteamDownloadsGroup, ()>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamDownloadsMessage {
    OpenDownloads,
    Indicator(KeyedChildEvent<SteamDownloadIndicatorKey, OpenDownloads>),
    State(NodeStateMessage),
}

impl From<OpenDownloads> for SteamDownloadsMessage {
    fn from(OpenDownloads: OpenDownloads) -> Self {
        SteamDownloadsMessage::OpenDownloads
    }
}

impl From<KeyedChildEvent<SteamDownloadIndicatorKey, OpenDownloads>> for SteamDownloadsMessage {
    fn from(event: KeyedChildEvent<SteamDownloadIndicatorKey, OpenDownloads>) -> Self {
        SteamDownloadsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for SteamDownloadsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SteamDownloadsMessage::State(message)
    }
}

impl Index<SteamDownloadIndicatorKey> for SteamDownloadsGroup {
    type Output = dyn IndicatorNode<SteamDownloadsGroup>;

    fn index(&self, key: SteamDownloadIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for SteamDownloadsGroup {
    type ChildKey = SteamDownloadIndicatorKey;
    type Child = dyn IndicatorNode<SteamDownloadsGroup>;
    type ChildMessage = OpenDownloads;
    type ChildInput<'parent> = &'parent ContentActivityReading;
    type Message = SteamDownloadsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamDownloadIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for SteamDownloadsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamDownloads.title())
    }
}

impl Default for SteamDownloadsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            indicators: {
                let indicators: [(
                    SteamDownloadIndicatorKey,
                    Box<dyn IndicatorNode<SteamDownloadsGroup>>,
                ); 2] = [
                    (
                        SteamDownloadIndicatorKey::Rate,
                        Box::new(DownloadRate::default()),
                    ),
                    (
                        SteamDownloadIndicatorKey::HiddenEntries,
                        Box::new(HiddenDownloads::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            press_states: opens_downloads(),
            state,
        }
    }
}

fn waiting_entries(activity: &SteamContentActivity) -> impl Iterator<Item = &SteamContentEntry> {
    activity
        .entries
        .iter()
        .filter(|entry| !matches!(entry, SteamContentEntry::Downloading(_)))
}

fn opens_downloads<Node>() -> PressStates<Node, ()>
where
    Node: PanelNode,
    Node::Message: From<OpenDownloads>,
{
    PressStates {
        current: |_node, _input| PressOffer::Offered(()),
        presses: BTreeMap::from([(
            (),
            vec![PressNode {
                gesture: MouseGesture::LeftClick,
                does: "open Steam's downloads page",
                respond: |_node: &Node, (), _input, _config| {
                    GestureResponse::Sends(Node::Message::from(OpenDownloads))
                },
            }],
        )]),
    }
}

impl GroupNode for SteamDownloadsGroup {
    type Parent = GamingMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                DownloadEntry::discovered_glyph(),
                "Each waiting download",
                DownloadEntry::listed_sections(),
            )
            .pressed(&DownloadEntry::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, input: GamingInput<'_>) -> Presence {
        match input.readings.content_activity.get() {
            Some(activity) if !activity.entries.is_empty() => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn child_input<'node>(&'node self, input: GamingInput<'node>) -> &'node ContentActivityReading {
        &input.readings.content_activity
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Queue(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let glyph = match download_activity(&input.readings.content_activity) {
            SteamDownloadActivity::Downloading => Phosphor::DownloadSimple(Weight::Regular).into(),
            SteamDownloadActivity::Quiet => self.node_glyph(),
        };
        let value = match download_activity(&input.readings.content_activity) {
            SteamDownloadActivity::Downloading => self[SteamDownloadIndicatorKey::Rate]
                .headline_value(
                    SteamDownloadIndicatorKey::Rate,
                    &input.readings.content_activity,
                    config,
                    clock,
                ),
            SteamDownloadActivity::Quiet => HeadlineValue::Absent,
        };
        let gestures = match placement {
            DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => NodeGestures::default(),
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                self.press_states
                    .offered(self, &input.readings.content_activity, config)
            }
        };
        GroupHeadline {
            title: self.to_string(),
            icon: glyph.view(config.theme.font.icon_size_px, text_color),
            value,
            gestures,
        }
    }
    fn headline_card<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        CardOffer::Card(
            self.press_states
                .offered(self, self.child_input(input), config)
                .hover_card([]),
        )
    }

    fn update(
        &mut self,
        group_key: &GamingGroupKey,
        message: SteamDownloadsMessage,
        _input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SteamDownloadsMessage> {
        match message {
            SteamDownloadsMessage::OpenDownloads
            | SteamDownloadsMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(OpenDownloads),
                ..
            }) => ProgramLaunch::from(SteamClientPage::Downloads).into(),
            SteamDownloadsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            SteamDownloadsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: GamingInput<'_>,
        _config: &Config,
    ) -> Subscription<SteamDownloadsMessage> {
        Subscription::none()
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &GamingGroupKey,
        input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<SteamDownloadsMessage> {
        let apps: Vec<SteamAppKey> = input
            .readings
            .content_activity
            .get()
            .into_iter()
            .flat_map(|activity| &activity.entries)
            .map(|entry| SteamAppKey::from(entry_app(entry)))
            .collect();
        self.indicators.retain(|key, _indicator| match key {
            SteamDownloadIndicatorKey::Entry(app) => apps.contains(app),
            SteamDownloadIndicatorKey::Rate | SteamDownloadIndicatorKey::HiddenEntries => true,
        });
        apps.into_iter().for_each(|app| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    SteamDownloadIndicatorKey::Entry(app.clone()),
                    Box::new(DownloadEntry::from(app)),
                ),
                group_key,
                &self.state,
            );
        });
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, SteamDownloadsMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, SteamDownloadsMessage>) -> Self {
        GamingMenuMessage::SteamDownloads(keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for SteamDownloadsMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::SteamDownloads(message) => Ok(message),
            other => Err(other),
        }
    }
}
