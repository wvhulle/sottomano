pub mod audio_group;
pub mod audio_session;
pub mod capture_group;
pub mod media_group;
pub mod menu_routing;
pub mod voice_dictation_group;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::Config;

use self::{
    audio_group::AudioGroup, audio_session::AudioSession, capture_group::CaptureGroup,
    media_group::MediaPlayers, voice_dictation_group::VoiceDictationGroup,
};

#[derive(Default)]
pub struct MediaMenu {
    pub media_players: MediaPlayers,
    pub audio_session: AudioSession,
    pub audio_group: AudioGroup,
    pub capture_group: CaptureGroup,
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
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        match &key.group {
            group if *group == self.audio_group.state.identity => {
                self.audio_group
                    .card(config, clock, &row, &self.audio_session.graph)
            }
            group if *group == self.capture_group.state.identity => {
                self.capture_group
                    .card(config, clock, &row, &self.audio_session.graph)
            }
            group if *group == self.voice_dictation_group.state.identity => {
                self.voice_dictation_group.card(config, clock, &row)
            }
            group => self
                .media_players
                .card(group, &row, config, clock, desktop_entries),
        }
    }
}
