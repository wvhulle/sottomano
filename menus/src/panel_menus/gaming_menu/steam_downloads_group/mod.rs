mod download_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::download_row::DownloadRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod download_rate_indicator;
mod downloading_indicator;
mod waiting_indicator;

use chrono::Locale;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_commands::steam_client_pages::{SteamClientPage, open_steam_client_page};
use sottomano_system_readings::{
    SnapshotDelivery,
    steam_client_files::steam_content_activity::{SteamContentActivity, SteamContentEntry},
};

use self::{
    download_rate_indicator::{download_queue_indicator, download_rate_indicator},
    downloading_indicator::downloading_indicator,
    waiting_indicator::{hidden_entries_indicator, waiting_indicator},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator, subscribed_snapshot::SubscribedSnapshot,
};

const SHOWN_WAITING_ENTRIES: usize = 4;
const OPEN_DOWNLOADS: &str = "open Steam's downloads page";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamDownloadActivity {
    Downloading,
    Quiet,
}

#[derive(Debug)]
pub enum SteamDownloadsMessage {
    ContentActivity(SnapshotDelivery<SteamContentActivity>),
}

#[derive(Debug, Clone, Copy)]
pub enum SteamDownloadsInteraction {
    OpenDownloadsPage,
}

#[derive(Default)]
pub struct SteamDownloadsGroup {
    content_activity: SubscribedSnapshot<SteamContentActivity>,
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

fn opens_downloads(indicator: GroupIndicator<'_>) -> GroupIndicator<'_> {
    indicator.on_press(OPEN_DOWNLOADS, SteamDownloadsInteraction::OpenDownloadsPage)
}

impl SteamDownloadsGroup {
    pub fn subscription() -> Subscription<SteamDownloadsMessage> {
        snapshot_subscription::<SteamContentActivity>(())
            .map(SteamDownloadsMessage::ContentActivity)
    }

    pub fn update(
        &mut self,
        message: SteamDownloadsMessage,
        clock: Clock,
    ) -> Task<SteamDownloadsMessage> {
        match message {
            SteamDownloadsMessage::ContentActivity(delivery) => {
                self.content_activity.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: SteamDownloadsInteraction,
    ) -> Task<SteamDownloadsMessage> {
        match interaction {
            SteamDownloadsInteraction::OpenDownloadsPage => logged_failure_task(
                "open Steam downloads page".to_owned(),
                open_steam_client_page(SteamClientPage::Downloads),
            ),
        }
    }

    #[must_use]
    pub fn download_activity(&self) -> SteamDownloadActivity {
        self.content_activity
            .get()
            .map_or(SteamDownloadActivity::Quiet, SteamDownloadActivity::from)
    }
}

fn download_rows(
    activity: &SteamContentActivity,
    clock: Clock,
    locale: Locale,
) -> Vec<GroupIndicator<'_>> {
    let rate_rows = match SteamDownloadActivity::from(activity) {
        SteamDownloadActivity::Downloading => vec![download_rate_indicator(activity, locale)],
        SteamDownloadActivity::Quiet => Vec::new(),
    };
    let downloading = activity.entries.iter().filter_map(|entry| match entry {
        SteamContentEntry::Downloading(installed_app) => {
            Some(downloading_indicator(installed_app, locale))
        }
        SteamContentEntry::Queued { .. } | SteamContentEntry::Delayed { .. } => None,
    });
    let waiting_entries: Vec<&SteamContentEntry> = activity
        .entries
        .iter()
        .filter(|entry| !matches!(entry, SteamContentEntry::Downloading(_)))
        .collect();
    let (shown_waiting, hidden_waiting) =
        waiting_entries.split_at(waiting_entries.len().min(SHOWN_WAITING_ENTRIES));
    let waiting = shown_waiting
        .iter()
        .map(|entry| waiting_indicator(entry, clock, locale));
    let hidden =
        (!hidden_waiting.is_empty()).then(|| hidden_entries_indicator(hidden_waiting.len()));
    rate_rows
        .into_iter()
        .chain(downloading)
        .chain(waiting)
        .chain(hidden)
        .collect()
}

#[derive(Clone, Copy)]
pub struct SteamDownloadsGroupNode<'model> {
    pub activity: &'model SteamContentActivity,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> SteamDownloadsGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::SteamDownloads)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::SteamDownloads.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::SteamDownloads,
            match SteamDownloadActivity::from(self.activity) {
                SteamDownloadActivity::Downloading => {
                    download_rate_indicator(self.activity, self.config.calendar.locale)
                }
                SteamDownloadActivity::Quiet => download_queue_indicator(),
            }
            .with_headline_glyph(Phosphor::DownloadSimple(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for SteamDownloadsGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        download_rows(group.activity, clock, group.config.calendar.locale)
            .into_iter()
            .map(|indicator| Box::new(DownloadRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl SteamDownloadsGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        self.content_activity
            .get()
            .filter(|activity| !activity.entries.is_empty())
            .map(|activity| {
                Box::new(SteamDownloadsGroupNode {
                    activity,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .into_iter()
            .collect()
    }
}
