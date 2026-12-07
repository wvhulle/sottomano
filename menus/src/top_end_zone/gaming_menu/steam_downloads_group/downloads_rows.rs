use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::steam_client_files::steam_content_activity::SteamContentEntry;
use sottomano_toml_config::Config;

use super::{
    SHOWN_WAITING_ENTRIES, SteamDownloadActivity, SteamDownloadsGroup, SteamDownloadsMessage,
    download_entry::{DownloadEntryInput, entry_app},
    download_rate::HiddenEntriesInput,
    waiting_entries,
};
use crate::{
    bottom_end_zone::session_menu::RowSelection,
    group_indicators::node_tree::{IndicatorState, NodePlace, PanelNode, PlacedReading},
};

impl SteamDownloadsGroup {
    fn entry_view<'node, Placed>(
        &'node self,
        config: &'node Config,
        entry: &'node SteamContentEntry,
        clock: Clock,
        place: NodePlace,
        selection: RowSelection,
        placed: &impl Fn(&IndicatorState, Element<'node, SteamDownloadsMessage>) -> Placed,
    ) -> Option<Placed> {
        let app_name = entry_app(entry).name.clone();
        let entry_row = self.entry_rows.iter().find(|entry_row| {
            entry_row.app_name == app_name && selection.admits(entry_row.state.effective_pin())
        })?;
        Some(placed(
            &entry_row.state,
            entry_row
                .view(
                    config,
                    clock,
                    DownloadEntryInput {
                        entry,
                        activity: &self.content_activity,
                        place,
                    },
                )
                .map(move |message| SteamDownloadsMessage::Entry(app_name.clone(), message)),
        ))
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamDownloadsMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            RowSelection::Listed,
            IndicatorState::menu_item,
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, SteamDownloadsMessage>) -> Placed,
    ) -> Vec<Placed> {
        let Some(activity) = self.content_activity.get() else {
            return Vec::new();
        };
        let rate = match SteamDownloadActivity::from(activity) {
            SteamDownloadActivity::Downloading
                if selection.admits(self.rate.state.effective_pin()) =>
            {
                vec![placed(
                    &self.rate.state,
                    self.rate
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: activity,
                                place,
                            },
                        )
                        .map(SteamDownloadsMessage::Rate),
                )]
            }
            SteamDownloadActivity::Downloading | SteamDownloadActivity::Quiet => Vec::new(),
        };
        let downloading = activity
            .entries
            .iter()
            .filter(|entry| matches!(entry, SteamContentEntry::Downloading(_)))
            .filter_map(|entry| self.entry_view(config, entry, clock, place, selection, &placed));
        let waiting_count = waiting_entries(activity).count();
        let shown_count = waiting_count.min(SHOWN_WAITING_ENTRIES);
        let waiting = waiting_entries(activity)
            .take(shown_count)
            .filter_map(|entry| self.entry_view(config, entry, clock, place, selection, &placed));
        let hidden_count = waiting_count - shown_count;
        let hidden = (hidden_count > 0
            && selection.admits(self.hidden_entries.state.effective_pin()))
        .then(|| {
            placed(
                &self.hidden_entries.state,
                self.hidden_entries
                    .view(
                        config,
                        clock,
                        HiddenEntriesInput {
                            hidden_count,
                            place,
                        },
                    )
                    .map(SteamDownloadsMessage::HiddenEntries),
            )
        });
        rate.into_iter()
            .chain(downloading)
            .chain(waiting)
            .chain(hidden)
            .collect()
    }
}
