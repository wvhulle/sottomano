use sottomano_surfaces::{
    hover_cards::MouseGesture,
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

use self::{
    download_rate::{DownloadQueue, DownloadRate},
    downloading_app::DownloadingApp,
    waiting_app::{HiddenEntries, WaitingApp},
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{
        DynIndicator, ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, Press,
    },
};

mod download_rate;
mod downloading_app;
mod waiting_app;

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

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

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

fn opens_downloads<'model>(gesture: MouseGesture) -> Press<'model, SteamDownloadsInteraction> {
    match gesture {
        MouseGesture::LeftClick => Press::Does {
            does: OPEN_DOWNLOADS,
            interaction: SteamDownloadsInteraction::OpenDownloadsPage,
        },
        MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => Press::Inert,
    }
}

#[derive(Clone, Copy)]
pub struct SteamDownloads<'model> {
    pub activity: &'model SteamContentActivity,
}

impl<'model> PanelNode<'model> for SteamDownloads<'model> {
    type Message = SteamDownloadsMessage;
    type Interaction = SteamDownloadsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::SteamDownloads.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::DownloadSimple(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let activity = self.activity;
        let rate = match SteamDownloadActivity::from(activity) {
            SteamDownloadActivity::Downloading => {
                Some(ErasedIndicator(DownloadRate { activity }).into())
            }
            SteamDownloadActivity::Quiet => None,
        };
        let downloading = activity.entries.iter().filter_map(|entry| match entry {
            SteamContentEntry::Downloading(installed_app) => {
                Some(ErasedIndicator(DownloadingApp { installed_app }).into())
            }
            SteamContentEntry::Queued { .. } | SteamContentEntry::Delayed { .. } => None,
        });
        let waiting_entries: Vec<&SteamContentEntry> = activity
            .entries
            .iter()
            .filter(|entry| !matches!(entry, SteamContentEntry::Downloading(_)))
            .collect();
        let shown_count = waiting_entries.len().min(SHOWN_WAITING_ENTRIES);
        let hidden_count = waiting_entries.len() - shown_count;
        let hidden =
            (hidden_count > 0).then(|| ErasedIndicator(HiddenEntries { hidden_count }).into());
        rate.into_iter()
            .chain(downloading)
            .chain(
                waiting_entries
                    .into_iter()
                    .take(shown_count)
                    .map(|entry| ErasedIndicator(WaitingApp { entry }).into()),
            )
            .chain(hidden)
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for SteamDownloads<'model> {
    type Headline = Box<dyn DynIndicator<'model> + 'model>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::SteamDownloads)
    }

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model> {
        match SteamDownloadActivity::from(self.activity) {
            SteamDownloadActivity::Downloading => ErasedIndicator(DownloadRate {
                activity: self.activity,
            })
            .into(),
            SteamDownloadActivity::Quiet => ErasedIndicator(DownloadQueue).into(),
        }
    }
}

impl SteamDownloadsGroup {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        self.content_activity
            .get()
            .filter(|activity| !activity.entries.is_empty())
            .map(|activity| ErasedGroup(SteamDownloads { activity }).into())
            .into_iter()
            .collect()
    }
}
