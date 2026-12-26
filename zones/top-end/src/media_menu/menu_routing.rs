use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::pipewire_audio::AppliedChange,
    v4l2_camera_holders::{CameraHolders, CameraHoldersSource},
};
use sottomano_toml_config::Config;

use super::{
    MediaMenu,
    audio_group::AudioMessage,
    audio_session::{AudioSession, AudioSessionMessage},
    capture_group::{CaptureMessage, CaptureReadings},
    media_group::MediaPlayersMessage,
    voice_dictation_group::VoiceDictationMessage,
};

#[derive(Debug, Clone)]
pub enum MediaMenuMessage {
    MediaPlayers(MediaPlayersMessage),
    AudioSession(AudioSessionMessage),
    Audio(AudioMessage),
    Capture(CaptureMessage),
    CameraHolders(Result<CameraHolders, <CameraHoldersSource as Source>::SourceError>),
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
            DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
            DrawPlacement::GroupRow(_) | DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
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
            self.capture_group
                .view(
                    config,
                    clock,
                    group_place,
                    self.capture_readings(),
                    &self.audio_session,
                )
                .map(MediaMenuMessage::Capture),
            self.voice_dictation_group
                .view(config, clock, group_place, (), ())
                .map(MediaMenuMessage::VoiceDictation),
        ];
        match placement {
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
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
                let captures_before = self.capture_readings().capturing_processes();
                let applied_change = self.audio_session.update(message, config, clock);
                NodeAction::Batch(vec![
                    self.audio_group
                        .follow_graph(applied_change, &self.audio_session.graph, config, clock)
                        .map(MediaMenuMessage::Audio),
                    self.capture_group
                        .follow_captures(
                            applied_change,
                            &captures_before,
                            CaptureReadings {
                                graph: &self.audio_session.graph,
                                camera_holders: &self.camera_holders,
                            },
                        )
                        .map(MediaMenuMessage::Capture),
                ])
            }
            MediaMenuMessage::CameraHolders(delivery) => {
                let captures_before = self.capture_readings().capturing_processes();
                self.camera_holders.receive(delivery, clock);
                self.capture_group
                    .follow_captures(
                        AppliedChange::Restructured,
                        &captures_before,
                        CaptureReadings {
                            graph: &self.audio_session.graph,
                            camera_holders: &self.camera_holders,
                        },
                    )
                    .map(MediaMenuMessage::Capture)
            }
            MediaMenuMessage::Audio(message) => self
                .audio_group
                .update(message, config, clock, &self.audio_session)
                .map(MediaMenuMessage::Audio),
            MediaMenuMessage::Capture(message) => self
                .capture_group
                .update(message, config, clock, &self.audio_session)
                .map(MediaMenuMessage::Capture),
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
                self.capture_group
                    .update(
                        CaptureMessage::State(shared.clone()),
                        config,
                        clock,
                        &self.audio_session,
                    )
                    .map(MediaMenuMessage::Capture),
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
            source_subscription(CameraHoldersSource).map(MediaMenuMessage::CameraHolders),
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
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, MediaMenuMessage>> {
        self.media_players
            .cascade_groups(config, clock, desktop_entries, layout, open_submenus)
            .into_iter()
            .map(|group| group.map(MediaMenuMessage::MediaPlayers))
            .chain(iter::once(
                CascadeGroup::with_rows_when_open(
                    self.audio_group.state.key.clone(),
                    self.audio_group.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.audio_session.graph,
                        &self.audio_session,
                    ),
                    open_submenus,
                    || {
                        self.audio_group
                            .rows_view(config, clock, layout, &self.audio_session.graph)
                    },
                )
                .map(MediaMenuMessage::Audio),
            ))
            .chain(
                (self.capture_group.presence() == Presence::Listed).then(|| {
                    CascadeGroup::with_rows_when_open(
                        self.capture_group.state.key.clone(),
                        self.capture_group.view(
                            config,
                            clock,
                            DrawPlacement::GroupRow(layout),
                            self.capture_readings(),
                            &self.audio_session,
                        ),
                        open_submenus,
                        || {
                            self.capture_group.rows_view(
                                config,
                                clock,
                                layout,
                                self.capture_readings(),
                            )
                        },
                    )
                    .map(MediaMenuMessage::Capture)
                }),
            )
            .chain(iter::once(
                CascadeGroup::with_rows_when_open(
                    self.voice_dictation_group.state.key.clone(),
                    self.voice_dictation_group.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        (),
                        (),
                    ),
                    open_submenus,
                    || self.voice_dictation_group.rows_view(config, clock, layout),
                )
                .map(MediaMenuMessage::VoiceDictation),
            ))
            .collect()
    }
}
