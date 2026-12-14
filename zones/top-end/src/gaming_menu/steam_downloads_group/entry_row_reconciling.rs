use sottomano_panel_nodes::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{
    DownloadRowMessage, SteamDownloadsGroup, SteamDownloadsMessage,
    download_entry::{DownloadEntryRow, entry_app},
};

impl SteamDownloadsGroup {
    pub(super) fn reconcile_rows(&mut self) {
        let app_names: Vec<String> = self
            .content_activity
            .get()
            .into_iter()
            .flat_map(|activity| activity.entries.iter())
            .map(|entry| entry_app(entry).name.clone())
            .collect();
        self.entry_rows
            .retain(|entry_row| app_names.contains(&entry_row.app_name));
        app_names.into_iter().for_each(|app_name| {
            if self
                .entry_rows
                .iter()
                .any(|entry_row| entry_row.app_name == app_name)
            {
                return;
            }
            let mut state = IndicatorState::from(
                self.state
                    .row_key(&NodeName::Named(app_name.clone().into())),
            );
            self.stored.prepare(&mut state);
            self.entry_rows.push(DownloadEntryRow { app_name, state });
        });
    }

    pub(super) fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SteamDownloadsMessage> {
        let entries: Vec<NodeAction<SteamDownloadsMessage>> = self
            .entry_rows
            .iter_mut()
            .map(|entry_row| {
                let app_name = entry_row.app_name.clone();
                entry_row
                    .update(
                        DownloadRowMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(move |message| SteamDownloadsMessage::Entry(app_name.clone(), message))
            })
            .collect();
        NodeAction::Batch(
            [
                self.rate
                    .update(
                        DownloadRowMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(SteamDownloadsMessage::Rate),
                self.hidden_entries
                    .update(
                        DownloadRowMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(SteamDownloadsMessage::HiddenEntries),
            ]
            .into_iter()
            .chain(entries)
            .collect(),
        )
    }
}
