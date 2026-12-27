pub mod audio_group;
pub mod audio_session;
pub mod capture_group;
pub mod media_group;
pub mod menu_routing;
pub mod voice_dictation_group;

use sottomano_panel_nodes::group_indicators::node_tree::CardOffer;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::NodeName,
    window_list::window_sounds::WindowSounds,
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries, v4l2_camera_holders::CameraHoldersSource,
};
use sottomano_toml_config::Config;

use self::{
    audio_group::AudioGroup,
    audio_session::AudioSession,
    capture_group::{CaptureGroup, CaptureReadings},
    media_group::MediaPlayers,
    voice_dictation_group::VoiceDictationGroup,
};

#[derive(Default)]
pub struct MediaMenu {
    pub media_players: MediaPlayers,
    pub audio_session: AudioSession,
    pub audio_group: AudioGroup,
    pub camera_holders: LatestSourceValue<CameraHoldersSource>,
    pub capture_group: CaptureGroup,
    pub voice_dictation_group: VoiceDictationGroup,
}

impl MediaMenu {
    #[must_use]
    pub fn capture_readings(&self) -> CaptureReadings<'_> {
        CaptureReadings {
            graph: &self.audio_session.graph,
            camera_holders: &self.camera_holders,
        }
    }

    #[must_use]
    pub fn window_sounds(&self) -> WindowSounds<'_> {
        WindowSounds {
            graph: &self.audio_session.graph,
            camera_holders: &self.camera_holders,
        }
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        let offered = match &key.group {
            group if *group == self.audio_group.state.key => {
                self.audio_group
                    .card(&self.audio_session.graph, &row, config, clock)
            }
            group if *group == self.capture_group.state.key => {
                self.capture_group
                    .card(self.capture_readings(), &row, config, clock)
            }
            group if *group == self.voice_dictation_group.state.key => {
                self.voice_dictation_group.card(&row, config, clock)
            }
            group => self
                .media_players
                .card(group, &row, config, clock, desktop_entries),
        };
        match offered {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }
}
