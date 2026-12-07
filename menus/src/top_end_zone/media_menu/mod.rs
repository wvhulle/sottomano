pub mod audio_group;
pub mod media_group;
pub mod menu_routing;
pub mod voice_dictation_group;

use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey, indicator_group_identity::NodeName,
};
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::Config;

use self::{
    audio_group::AudioGroup, media_group::MediaPlayers, voice_dictation_group::VoiceDictationGroup,
};
use crate::group_indicators::node_tree::{NodeCard, NodePlace};

#[derive(Clone, Copy)]
pub struct MediaMenuInput<'input> {
    pub place: NodePlace,
    pub desktop_entries: &'input DesktopEntries,
}

#[derive(Default)]
pub struct MediaMenu {
    pub media_players: MediaPlayers,
    pub audio_group: AudioGroup,
    pub voice_dictation_group: VoiceDictationGroup,
}

impl MediaMenu {
    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> NodeCard {
        let row = NodeName::Named(key.name.clone());
        match &key.group {
            group if *group == self.audio_group.state.identity => {
                self.audio_group.card(&row, config)
            }
            group if *group == self.voice_dictation_group.state.identity => {
                self.voice_dictation_group.card(&row, config)
            }
            group => self
                .media_players
                .card(group, &row, config, clock, desktop_entries),
        }
    }
}
