use self::{audio_group::AudioGroupNode, voice_dictation_group::VoiceDictationGroupNode};
use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
pub mod audio_group;
pub mod media_group;
pub mod menu_routing;
pub mod voice_dictation_group;

use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::Config;

use self::{
    audio_group::AudioGroup, media_group::MediaGroup, voice_dictation_group::VoiceDictationGroup,
};

#[derive(Default)]
pub struct MediaMenu {
    pub media_group: MediaGroup,
    pub audio_group: AudioGroup,
    pub voice_dictation_group: VoiceDictationGroup,
}

impl MediaMenu {}

impl MediaMenu {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        desktop_entries: &'model DesktopEntries,
    ) -> Vec<BoxedNode<'model>> {
        let fixed_groups: [BoxedNode<'model>; 2] = [
            Box::new(AudioGroupNode {
                audio: &self.audio_group,
                config,
                node_states,
            }),
            Box::new(VoiceDictationGroupNode {
                voice_dictation: &self.voice_dictation_group,
                config,
                node_states,
            }),
        ];
        self.media_group
            .group_nodes(config, node_states, desktop_entries)
            .into_iter()
            .chain(fixed_groups)
            .collect()
    }
}
