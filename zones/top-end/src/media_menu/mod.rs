use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, MenuGroup, RestoredStates, panel_node::PanelNode,
};
use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue,
    menu_handles::{group_menu_topic::GroupMenuTopic, menu_group_keys::MediaGroupKey},
    window_list::window_sounds::WindowSounds,
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::mpris_players::{MediaSource, PlayerBusOwnersSource},
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    v4l2_camera_holders::CameraHoldersSource,
};

use self::{
    audio_group::AudioGroup,
    audio_session::AudioSession,
    capture_group::{CaptureGroup, CaptureReadings},
    menu_routing::MediaMenuMessage,
    voice_dictation_group::VoiceDictationGroup,
};

pub mod audio_group;
pub mod audio_session;
pub mod capture_group;
pub mod media_group;
pub mod menu_routing;
pub mod voice_dictation_group;

pub struct MediaMenu {
    pub audio_session: AudioSession,
    pub camera_holders: LatestSourceValue<CameraHoldersSource>,
    pub player_owners: LatestSourceValue<PlayerBusOwnersSource>,
    pub player_media: BTreeMap<String, LatestSourceValue<MediaSource>>,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub stored: RestoredStates,
    pub groups: BTreeMap<MediaGroupKey, Box<dyn MenuGroup<MediaMenu>>>,
}

#[derive(Clone, Copy)]
pub struct MediaInput<'menu> {
    pub audio_session: &'menu AudioSession,
    pub camera_holders: &'menu LatestSourceValue<CameraHoldersSource>,
    pub player_media: &'menu BTreeMap<String, LatestSourceValue<MediaSource>>,
    pub desktop_entries: &'menu DesktopEntries,
}

impl Default for MediaMenu {
    fn default() -> Self {
        let groups: [(MediaGroupKey, Box<dyn MenuGroup<MediaMenu>>); 3] = [
            (MediaGroupKey::Audio, Box::<AudioGroup>::default()),
            (MediaGroupKey::Capture, Box::<CaptureGroup>::default()),
            (
                MediaGroupKey::VoiceDictation,
                Box::<VoiceDictationGroup>::default(),
            ),
        ];
        Self {
            audio_session: AudioSession::default(),
            camera_holders: LatestSourceValue::default(),
            player_owners: LatestSourceValue::default(),
            player_media: BTreeMap::new(),
            session_bus: BusLink::default(),
            system_bus: BusLink::default(),
            stored: RestoredStates::default(),
            groups: BTreeMap::from(groups),
        }
    }
}

impl MediaMenu {
    #[must_use]
    pub fn input<'menu>(&'menu self, desktop_entries: &'menu DesktopEntries) -> MediaInput<'menu> {
        MediaInput {
            audio_session: &self.audio_session,
            camera_holders: &self.camera_holders,
            player_media: &self.player_media,
            desktop_entries,
        }
    }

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
}

impl Index<MediaGroupKey> for MediaMenu {
    type Output = dyn MenuGroup<MediaMenu>;

    fn index(&self, key: MediaGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for MediaMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::Media.title())
    }
}

impl PanelNode for MediaMenu {
    type ChildKey = MediaGroupKey;
    type Child = dyn MenuGroup<MediaMenu>;
    type ChildMessage = MediaMenuMessage;
    type ChildInput<'parent> = MediaInput<'parent>;
    type Message = MediaMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = MediaGroupKey> {
        self.groups.keys().cloned()
    }
}
