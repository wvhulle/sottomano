use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_bottom_end_zone::session_menu::RowSelection;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, IndicatorState, PanelNode,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::steam_client_files::steam_content_activity::SteamContentEntry;
use sottomano_toml_config::Config;

use super::{
    SHOWN_WAITING_ENTRIES, SteamDownloadActivity, SteamDownloadsGroup, SteamDownloadsMessage,
    download_entry::{DownloadEntryFromParent, entry_app},
    download_rate::HiddenEntriesFromParent,
    waiting_entries,
};

impl SteamDownloadsGroup {
    fn entry_view<'node, Placed>(
        &'node self,
        config: &'node Config,
        entry: &'node SteamContentEntry,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        placed: &impl Fn(&IndicatorState, Element<'node, SteamDownloadsMessage>) -> Placed,
    ) -> Option<Placed> {
        let app_name = entry_app(entry).name.clone();
        let entry_row = self.entry_rows.iter().find(|entry_row| {
            entry_row.app_name == app_name
                && selection.admits(entry_row.state.effective_pin(&self.state))
        })?;
        Some(placed(
            &entry_row.state,
            entry_row
                .view(
                    config,
                    clock,
                    place,
                    DownloadEntryFromParent {
                        entry,
                        activity: &self.content_activity,
                    },
                    &self.state,
                )
                .map(move |message| SteamDownloadsMessage::Entry(app_name.clone(), message)),
        ))
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, SteamDownloadsMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, SteamDownloadsMessage>) -> Placed,
    ) -> Vec<Placed> {
        let Some(activity) = self.content_activity.get() else {
            return Vec::new();
        };
        let rate = match SteamDownloadActivity::from(activity) {
            SteamDownloadActivity::Downloading
                if selection.admits(self.rate.state.effective_pin(&self.state)) =>
            {
                vec![placed(
                    &self.rate.state,
                    self.rate
                        .view(config, clock, place, activity, &self.state)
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
            && selection.admits(self.hidden_entries.state.effective_pin(&self.state)))
        .then(|| {
            placed(
                &self.hidden_entries.state,
                self.hidden_entries
                    .view(
                        config,
                        clock,
                        place,
                        HiddenEntriesFromParent { hidden_count },
                        &self.state,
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
