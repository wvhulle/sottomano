use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::background_work::pushed_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::{
    Source, steam_client_files::steam_content_activity::SteamContentActivitySource,
};
mod download_entry;
mod download_rate;
mod downloads_rows;
mod entry_row_reconciling;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction, NodeGesture,
        NodeGestures, NodeStateMessage, PanelItem, PanelNode, PinState, Presence, RestoredStates,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::steam_client_pages::{SteamClientPage, open_steam_client_page};
use sottomano_system_readings::steam_client_files::steam_content_activity::{
    SteamContentActivity, SteamContentEntry,
};
use sottomano_toml_config::Config;

use self::{
    download_entry::{DownloadEntryFromParent, DownloadEntryRow, entry_app},
    download_rate::{
        DOWNLOAD_RATE_NAME, DownloadRateRow, HIDDEN_ENTRIES_NAME, HiddenEntriesFromParent,
        HiddenEntriesRow,
    },
};

const SHOWN_WAITING_ENTRIES: usize = 4;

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

#[derive(Debug, Clone)]
pub enum DownloadRowMessage {
    OpenDownloads,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DownloadRowMessage {
    fn from(message: NodeStateMessage) -> Self {
        DownloadRowMessage::State(message)
    }
}

pub struct SteamDownloadsGroup {
    pub content_activity: LatestSourceValue<SteamContentActivitySource>,
    pub rate: DownloadRateRow,
    pub entry_rows: Vec<DownloadEntryRow>,
    pub hidden_entries: HiddenEntriesRow,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamDownloadsMessage {
    ContentActivity(
        Result<Arc<SteamContentActivity>, <SteamContentActivitySource as Source>::SourceError>,
    ),
    Rate(DownloadRowMessage),
    Entry(String, DownloadRowMessage),
    HiddenEntries(DownloadRowMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for SteamDownloadsMessage {
    fn from(message: NodeStateMessage) -> Self {
        SteamDownloadsMessage::State(message)
    }
}

impl Default for SteamDownloadsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::SteamDownloads,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            content_activity: LatestSourceValue::default(),
            rate: DownloadRateRow {
                state: row_state(DOWNLOAD_RATE_NAME),
            },
            entry_rows: Vec::new(),
            hidden_entries: HiddenEntriesRow {
                state: row_state(HIDDEN_ENTRIES_NAME),
            },
            stored: RestoredStates::Unrestored,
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

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, SteamDownloadsMessage> {
        IconGlyph::from(match self.download_activity() {
            SteamDownloadActivity::Downloading => Phosphor::DownloadSimple(Weight::Regular),
            SteamDownloadActivity::Quiet => Phosphor::Queue(Weight::Regular),
        })
        .view(config.theme.font.icon_size_px, text_color)
    }
}

const OPEN_DOWNLOADS: &str = "open Steam's downloads page";

fn opens_downloads<'node>() -> NodeGestures<'node, DownloadRowMessage> {
    NodeGestures {
        gestures: vec![NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: OPEN_DOWNLOADS.into(),
            response: GestureResponse::Sends(DownloadRowMessage::OpenDownloads),
        }],
    }
}

fn opened_downloads() -> NodeAction<SteamDownloadsMessage> {
    logged_failure_task(
        "open Steam downloads page".to_owned(),
        open_steam_client_page(SteamClientPage::Downloads),
    )
    .into()
}

impl PanelNode for SteamDownloadsGroup {
    type Message = SteamDownloadsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, SteamDownloadsMessage> {
        let headline = match self.content_activity.get() {
            Some(activity)
                if SteamDownloadActivity::from(activity) == SteamDownloadActivity::Downloading =>
            {
                DownloadRateRow::value_view(config, activity).map(SteamDownloadsMessage::Rate)
            }
            Some(_) | None => Space::new().into(),
        };
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(headline)
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(headline)
                        .pressed_by(self.gestures(config, ()))
                        .group_view(&self.state, config)
                });
                Row::with_children(pinned_headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    placement,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => self.gestures(config, ()).panel_item(
                row![self.icon_view(config), headline]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            ),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, SteamDownloadsMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: OPEN_DOWNLOADS.into(),
                response: GestureResponse::Sends(SteamDownloadsMessage::Rate(
                    DownloadRowMessage::OpenDownloads,
                )),
            }],
        }
    }

    fn update(
        &mut self,
        message: SteamDownloadsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<SteamDownloadsMessage> {
        match message {
            SteamDownloadsMessage::ContentActivity(delivery) => {
                self.content_activity.receive_pushed(delivery);
                self.reconcile_rows();
                NodeAction::None
            }
            SteamDownloadsMessage::Rate(DownloadRowMessage::OpenDownloads)
            | SteamDownloadsMessage::Entry(_, DownloadRowMessage::OpenDownloads)
            | SteamDownloadsMessage::HiddenEntries(DownloadRowMessage::OpenDownloads) => {
                opened_downloads()
            }
            SteamDownloadsMessage::Rate(message) => self
                .rate
                .update(message, config, clock, &self.state)
                .map(SteamDownloadsMessage::Rate),
            SteamDownloadsMessage::HiddenEntries(message) => self
                .hidden_entries
                .update(message, config, clock, &self.state)
                .map(SteamDownloadsMessage::HiddenEntries),
            SteamDownloadsMessage::Entry(app_name, message) => {
                let Some(entry_row) = self
                    .entry_rows
                    .iter_mut()
                    .find(|entry_row| entry_row.app_name == app_name)
                else {
                    return NodeAction::None;
                };
                entry_row
                    .update(message, config, clock, &self.state)
                    .map(move |message| SteamDownloadsMessage::Entry(app_name.clone(), message))
            }
            SteamDownloadsMessage::State(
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
            SteamDownloadsMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<SteamDownloadsMessage> {
        pushed_subscription(SteamContentActivitySource).map(SteamDownloadsMessage::ContentActivity)
    }
}

impl SteamDownloadsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SteamDownloads.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let Some(activity) = self.content_activity.get() else {
            return Some(self.gestures(config, ()).hover_card(Vec::new()));
        };
        if *row == self.rate.name() {
            return Some(self.rate.hover_card(config, clock, activity, &self.state));
        }
        if *row == self.hidden_entries.name() {
            let waiting_count = waiting_entries(activity).count();
            let hidden_count = waiting_count - waiting_count.min(SHOWN_WAITING_ENTRIES);
            return Some(self.hidden_entries.hover_card(
                config,
                clock,
                HiddenEntriesFromParent { hidden_count },
                &self.state,
            ));
        }
        let Some(entry) = activity
            .entries
            .iter()
            .find(|entry| NodeName::Named(entry_app(entry).name.clone().into()) == *row)
        else {
            return Some(self.gestures(config, ()).hover_card(Vec::new()));
        };
        let entry_row = self
            .entry_rows
            .iter()
            .find(|entry_row| entry_row.app_name == entry_app(entry).name)?;
        Some(entry_row.hover_card(
            config,
            clock,
            DownloadEntryFromParent {
                entry,
                activity: &self.content_activity,
            },
            &self.state,
        ))
    }
}
