use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::Config;

use super::{
    MediaMenu,
    audio_group::AudioMessage,
    audio_session::{AudioSession, AudioSessionMessage},
    media_group::MediaPlayersMessage,
    voice_dictation_group::VoiceDictationMessage,
};

#[derive(Debug, Clone)]
pub enum MediaMenuMessage {
    MediaPlayers(MediaPlayersMessage),
    AudioSession(AudioSessionMessage),
    Audio(AudioMessage),
    VoiceDictation(VoiceDictationMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for MediaMenu {
    type Message = MediaMenuMessage;
    type FromParent<'parent> = &'parent DesktopEntries;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MediaMenuMessage> {
        let group_place = match placement {
            DrawPlacement::MenuRow(layout) => DrawPlacement::MenuHeader(layout),
            DrawPlacement::MenuHeader(_) | DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                placement
            }
        };
        let groups = [
            self.media_players
                .view(config, clock, placement, from_parent, ())
                .map(MediaMenuMessage::MediaPlayers),
            self.audio_group
                .view(
                    config,
                    clock,
                    group_place,
                    &self.audio_session.graph,
                    &self.audio_session,
                )
                .map(MediaMenuMessage::Audio),
            self.voice_dictation_group
                .view(config, clock, group_place, (), ())
                .map(MediaMenuMessage::VoiceDictation),
        ];
        match placement {
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(groups).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(groups).align_y(Alignment::Center).into()
            }
        }
    }

    fn update(
        &mut self,
        message: MediaMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MediaMenuMessage> {
        match message {
            MediaMenuMessage::MediaPlayers(message) => self
                .media_players
                .update(message, config, clock, ())
                .map(MediaMenuMessage::MediaPlayers),
            MediaMenuMessage::AudioSession(message) => {
                let applied_change = self.audio_session.update(message, config);
                NodeAction::Batch(vec![
                    self.audio_group
                        .follow_graph(applied_change, &self.audio_session.graph, config, clock)
                        .map(MediaMenuMessage::Audio),
                ])
            }
            MediaMenuMessage::Audio(message) => self
                .audio_group
                .update(message, config, clock, &self.audio_session)
                .map(MediaMenuMessage::Audio),
            MediaMenuMessage::VoiceDictation(message) => self
                .voice_dictation_group
                .update(message, config, clock, ())
                .map(MediaMenuMessage::VoiceDictation),
            MediaMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.media_players
                    .update(
                        MediaPlayersMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(MediaMenuMessage::MediaPlayers),
                self.audio_group
                    .update(
                        AudioMessage::State(shared.clone()),
                        config,
                        clock,
                        &self.audio_session,
                    )
                    .map(MediaMenuMessage::Audio),
                self.voice_dictation_group
                    .update(VoiceDictationMessage::State(shared), config, clock, ())
                    .map(MediaMenuMessage::VoiceDictation),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<MediaMenuMessage> {
        Subscription::batch([
            self.media_players
                .subscription(config, ())
                .map(MediaMenuMessage::MediaPlayers),
            AudioSession::subscription().map(MediaMenuMessage::AudioSession),
            self.voice_dictation_group
                .subscription(config, ())
                .map(MediaMenuMessage::VoiceDictation),
        ])
    }
}

impl MediaMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        desktop_entries: &'node DesktopEntries,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, MediaMenuMessage>> {
        self.media_players
            .cascade_groups(config, clock, desktop_entries, layout)
            .into_iter()
            .map(|group| group.map(MediaMenuMessage::MediaPlayers))
            .chain(iter::once(
                CascadeGroup {
                    identity: self.audio_group.state.identity.clone(),
                    header: self.audio_group.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        &self.audio_session.graph,
                        &self.audio_session,
                    ),
                    rows: self.audio_group.rows_view(
                        config,
                        clock,
                        layout,
                        &self.audio_session.graph,
                    ),
                }
                .map(MediaMenuMessage::Audio),
            ))
            .chain(iter::once(
                CascadeGroup {
                    identity: self.voice_dictation_group.state.identity.clone(),
                    header: self.voice_dictation_group.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        (),
                        (),
                    ),
                    rows: self.voice_dictation_group.rows_view(config, clock, layout),
                }
                .map(MediaMenuMessage::VoiceDictation),
            ))
            .collect()
    }
}
