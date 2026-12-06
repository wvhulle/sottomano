pub mod audio_group;
pub mod media_group;
pub mod menu_routing;
pub mod voice_dictation_group;

use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;

use self::{
    audio_group::AudioGroup, media_group::MediaGroup, voice_dictation_group::VoiceDictationGroup,
};
use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode};

#[derive(Default)]
pub struct MediaMenu {
    pub media_group: MediaGroup,
    pub audio_group: AudioGroup,
    pub voice_dictation_group: VoiceDictationGroup,
}

impl MediaMenu {
    #[must_use]
    pub fn group_nodes<'model>(
        &'model self,
        desktop_entries: &'model DesktopEntries,
        clock: Clock,
    ) -> Vec<ErasedNode<'model>> {
        self.media_group
            .group_nodes(desktop_entries, clock)
            .into_iter()
            .chain([
                ErasedGroup(&self.audio_group).into(),
                ErasedGroup(&self.voice_dictation_group).into(),
            ])
            .collect()
    }
}
