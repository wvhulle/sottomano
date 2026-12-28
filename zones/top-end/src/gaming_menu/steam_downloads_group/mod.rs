mod download_entry;
mod download_rate;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, ChildNodes, DrawPlacement, GestureResponse, GroupHeadline, GroupState,
    HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
    Presence, PressStates,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::steam_library_indicators::{SteamAppKey, SteamDownloadIndicatorKey},
};
use sottomano_system_commands::steam_client_pages::SteamClientPage;
use sottomano_system_readings::{
    Source,
    steam_client_files::steam_content_activity::{
        SteamContentActivity, SteamContentActivitySource, SteamContentEntry,
    },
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
    pub content_activity: ContentActivityReading,
    pub indicators: ChildNodes<SteamDownloadsGroup>,
    pub press_states: PressStates<SteamDownloadsGroup, ()>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamDownloadsMessage {
    ContentActivity(
        Result<SteamContentActivity, <SteamContentActivitySource as Source>::SourceError>,
    ),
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
        &self.indicators[key]
    }
}

impl PanelNode for SteamDownloadsGroup {
    type ChildKey = SteamDownloadIndicatorKey;
    type Child = dyn IndicatorNode<SteamDownloadsGroup>;
    type ChildMessage = OpenDownloads;
    type ChildInput<'parent> = &'parent ContentActivityReading;
    type Message = SteamDownloadsMessage;

    fn child_keys(&self) -> impl Iterator<Item = SteamDownloadIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for SteamDownloadsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::SteamDownloads.title())
    }
}

impl Default for SteamDownloadsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::SteamDownloads,
        ));
        Self {
            content_activity: LatestSourceValue::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    SteamDownloadIndicatorKey::Rate,
                    DownloadRate::default(),
                )
                .quiet(
                    &state,
                    SteamDownloadIndicatorKey::HiddenEntries,
                    HiddenDownloads::default(),
                ),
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

impl SteamDownloadsGroup {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match self.content_activity.get() {
            Some(activity) if !activity.entries.is_empty() => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn download_activity(&self) -> SteamDownloadActivity {
        self.content_activity
            .get()
            .map_or(SteamDownloadActivity::Quiet, SteamDownloadActivity::from)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamDownloadsMessage>> {
        self.indicators
            .menu_rows(&self.content_activity, &self.state, config, clock, layout)
    }

    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, SteamDownloadsMessage> {
        let glyph = match self.download_activity() {
            SteamDownloadActivity::Downloading => Phosphor::DownloadSimple(Weight::Regular),
            SteamDownloadActivity::Quiet => Phosphor::Queue(Weight::Regular),
        };
        let value = match self.download_activity() {
            SteamDownloadActivity::Downloading => self.indicators.value(
                SteamDownloadIndicatorKey::Rate,
                &self.content_activity,
                config,
                clock,
            ),
            SteamDownloadActivity::Quiet => HeadlineValue::Absent,
        };
        let gestures = match placement {
            DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => NodeGestures::default(),
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                self.press_states
                    .offered(self, &self.content_activity, config)
            }
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color),
                value,
                gestures,
            },
            &self.content_activity,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> CardOffer {
        match self
            .indicators
            .named_card(row, &self.content_activity, config, clock)
        {
            CardOffer::Card(indicator_card) => CardOffer::Card(indicator_card),
            CardOffer::NoCard => CardOffer::Card(
                self.press_states
                    .offered(self, &self.content_activity, config)
                    .hover_card([]),
            ),
        }
    }

    fn reconcile_entries(&mut self) {
        let apps: Vec<SteamAppKey> = self
            .content_activity
            .get()
            .into_iter()
            .flat_map(|activity| &activity.entries)
            .map(|entry| SteamAppKey::from(entry_app(entry)))
            .collect();
        self.indicators.entries.retain(|key, _entry| match key {
            SteamDownloadIndicatorKey::Entry(app) => apps.contains(app),
            SteamDownloadIndicatorKey::Rate | SteamDownloadIndicatorKey::HiddenEntries => true,
        });
        apps.into_iter().for_each(|app| {
            self.indicators.renew_quiet(
                &self.state,
                SteamDownloadIndicatorKey::Entry(app.clone()),
                DownloadEntry::from(app),
            );
        });
    }

    pub fn update(
        &mut self,
        message: SteamDownloadsMessage,
        clock: Clock,
    ) -> NodeAction<SteamDownloadsMessage> {
        match message {
            SteamDownloadsMessage::ContentActivity(delivery) => {
                self.content_activity.receive(delivery, clock);
                self.reconcile_entries();
                NodeAction::None
            }
            SteamDownloadsMessage::OpenDownloads
            | SteamDownloadsMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(OpenDownloads),
                ..
            }) => ProgramLaunch::from(SteamClientPage::Downloads).into(),
            SteamDownloadsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            SteamDownloadsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<SteamDownloadsMessage> {
        source_subscription(SteamContentActivitySource).map(SteamDownloadsMessage::ContentActivity)
    }
}
