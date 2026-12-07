use sottomano_surfaces::{
    background_runtime::background_work::snapshot_subscription,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};

use crate::group_indicators::node_tree::PlacedReading;
mod download_entry;
mod download_rate;
mod downloads_rows;
mod entry_row_reconciling;

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_commands::steam_client_pages::{SteamClientPage, open_steam_client_page};
use sottomano_system_readings::{
    SnapshotFetch,
    steam_client_files::steam_content_activity::{SteamContentActivity, SteamContentEntry},
};
use sottomano_toml_config::Config;

use self::{
    download_entry::{DownloadEntryRow, entry_app, entry_sections},
    download_rate::{
        DOWNLOAD_RATE_NAME, DownloadRateRow, HIDDEN_ENTRIES_NAME, HiddenEntriesInput,
        HiddenEntriesRow,
    },
};
use crate::{
    bottom_end_zone::session_menu::RowSelection,
    group_indicators::{
        node_tree::{
            GestureResponse, GroupState, IndicatorState, NodeAction, NodeGesture, NodeGestures,
            NodePlace, NodeStateMessage, PanelItem, PanelNode, PinState, Presence, RestoredStates,
        },
        subscribed_snapshot::SubscribedSnapshot,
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
    pub content_activity: SubscribedSnapshot<SteamContentActivity>,
    pub rate: DownloadRateRow,
    pub entry_rows: Vec<DownloadEntryRow>,
    pub hidden_entries: HiddenEntriesRow,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum SteamDownloadsMessage {
    ContentActivity(SnapshotFetch<SteamContentActivity>),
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
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            content_activity: SubscribedSnapshot::default(),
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
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, SteamDownloadsMessage> {
        let headline = match self.content_activity.get() {
            Some(activity)
                if SteamDownloadActivity::from(activity) == SteamDownloadActivity::Downloading =>
            {
                DownloadRateRow::value_view(config, activity).map(SteamDownloadsMessage::Rate)
            }
            Some(_) | None => Space::new().into(),
        };
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(headline)
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let pinned_headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(headline)
                        .pressed_by(self.gestures(config, place))
                        .group_view(&self.state, config)
                });
                Row::with_children(pinned_headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    place,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            NodePlace::Handle(_) => self.gestures(config, place).panel_item(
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
        _input: NodePlace,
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
    ) -> NodeAction<SteamDownloadsMessage> {
        match message {
            SteamDownloadsMessage::ContentActivity(delivery) => {
                self.content_activity.receive(delivery, clock);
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
                .update(message, config, clock)
                .map(SteamDownloadsMessage::Rate),
            SteamDownloadsMessage::HiddenEntries(message) => self
                .hidden_entries
                .update(message, config, clock)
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
                    .update(message, config, clock)
                    .map(move |message| SteamDownloadsMessage::Entry(app_name.clone(), message))
            }
            SteamDownloadsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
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
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<SteamDownloadsMessage> {
        snapshot_subscription::<SteamContentActivity>(())
            .map(SteamDownloadsMessage::ContentActivity)
    }
}

impl SteamDownloadsGroup {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SteamDownloads.title())
    }

    pub fn card(&self, config: &Config, _clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let place = NodePlace::PanelItem;
        let Some(activity) = self.content_activity.get() else {
            return Some(self.gestures(config, place).hover_card(Vec::new()));
        };
        if *row == self.rate.name() {
            return Some(
                self.rate
                    .gestures(
                        config,
                        PlacedReading {
                            reading: activity,
                            place,
                        },
                    )
                    .hover_card(Vec::new()),
            );
        }
        if *row == self.hidden_entries.name() {
            let waiting_count = waiting_entries(activity).count();
            let hidden_count = waiting_count - waiting_count.min(SHOWN_WAITING_ENTRIES);
            return Some(
                self.hidden_entries
                    .gestures(
                        config,
                        HiddenEntriesInput {
                            hidden_count,
                            place,
                        },
                    )
                    .hover_card(Vec::new()),
            );
        }
        let Some(entry) = activity
            .entries
            .iter()
            .find(|entry| NodeName::Named(entry_app(entry).name.clone().into()) == *row)
        else {
            return Some(self.gestures(config, place).hover_card(Vec::new()));
        };
        Some(
            opens_downloads().hover_card(
                self.content_activity
                    .hover_card_with(entry_sections(entry, config.calendar.locale)),
            ),
        )
    }
}
