use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, change_groups,
    panel_node::PanelNode as IndexedNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{SourceDelivery, source_subscription},
        clock::Clock,
    },
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::CommandOutcome,
    },
    menu_handles::{menu_group_keys::MediaGroupKey, node_key::NodeKey},
};
use sottomano_system_readings::{
    Source,
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::{
        mpris_players::{MediaSource, PlayerBusOwners, PlayerBusOwnersSource},
        pipewire_audio::AppliedChange,
    },
    v4l2_camera_holders::{CameraHolders, CameraHoldersSource},
};
use sottomano_toml_config::Config;

use super::{
    MediaInput, MediaMenu,
    audio_group::AudioMessage,
    audio_session::{AudioSession, AudioSessionMessage},
    capture_group::CaptureMessage,
    media_group::PlayerMessage,
    voice_dictation_group::VoiceDictationMessage,
};

#[derive(Debug, Clone)]
pub enum MediaMenuMessage {
    PlayerOwners(Result<PlayerBusOwners, <PlayerBusOwnersSource as Source>::SourceError>),
    PlayerSampled(String, Box<SourceDelivery<MediaSource>>),
    Player(String, PlayerMessage),
    AudioSession(AudioSessionMessage),
    Audio(AudioMessage),
    Capture(CaptureMessage),
    CameraHolders(Result<CameraHolders, <CameraHoldersSource as Source>::SourceError>),
    VoiceDictation(VoiceDictationMessage),
    Shared(NodeStateMessage),
}

impl MediaMenu {
    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        desktop_entries: &'node DesktopEntries,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, MediaMenuMessage>> {
        self.group_cascades(
            self.input(desktop_entries),
            config,
            clock,
            layout,
            open_submenus,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> Option<HoverCard> {
        match self.group_card(key, self.input(desktop_entries), config, clock) {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }

    fn reading_changed(
        &mut self,
        changed_groups: &[MediaGroupKey],
        desktop_entries: &DesktopEntries,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MediaMenuMessage> {
        let input = MediaInput {
            audio_session: &self.audio_session,
            camera_holders: &self.camera_holders,
            player_media: &self.player_media,
            desktop_entries,
        };
        change_groups(&mut self.groups, |key, group| {
            if changed_groups.contains(&key) {
                group.menu_reading_changed(key, input, config, clock)
            } else {
                NodeAction::None
            }
        })
    }

    fn group_update(
        &mut self,
        key: MediaGroupKey,
        message: MediaMenuMessage,
        desktop_entries: &DesktopEntries,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MediaMenuMessage> {
        let input = MediaInput {
            audio_session: &self.audio_session,
            camera_holders: &self.camera_holders,
            player_media: &self.player_media,
            desktop_entries,
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }
}

impl PanelNode for MediaMenu {
    type Message = MediaMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent DesktopEntries;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        (): (),
        desktop_entries: &'node DesktopEntries,
    ) -> Element<'node, MediaMenuMessage> {
        let input = self.input(desktop_entries);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                Column::with_children(self.group_views(
                    input,
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                ))
                .into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(self.group_views(input, config, clock, placement))
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: MediaMenuMessage,
        config: &Config,
        clock: Clock,
        desktop_entries: &DesktopEntries,
    ) -> NodeAction<MediaMenuMessage> {
        match message {
            MediaMenuMessage::PlayerOwners(delivery) => {
                self.player_owners_delivered(delivery, clock);
                NodeAction::None
            }
            MediaMenuMessage::PlayerSampled(bus, delivery) => {
                self.player_sampled(bus, *delivery, desktop_entries, config, clock)
            }
            MediaMenuMessage::Player(bus, PlayerMessage::CommandRefused(refusal)) => {
                if let Some(media) = self.player_media.get_mut(&bus) {
                    media.apply_command(CommandOutcome::Refused { refusal });
                }
                NodeAction::None
            }
            MediaMenuMessage::AudioSession(message) => {
                self.audio_session.update(message, config, clock);
                match self.audio_session.latest_change {
                    AppliedChange::Measured => self.reading_changed(
                        &[MediaGroupKey::Audio],
                        desktop_entries,
                        config,
                        clock,
                    ),
                    AppliedChange::Restructured => self.reading_changed(
                        &[MediaGroupKey::Audio, MediaGroupKey::Capture],
                        desktop_entries,
                        config,
                        clock,
                    ),
                }
            }
            MediaMenuMessage::CameraHolders(delivery) => {
                self.camera_holders.receive(delivery, clock);
                self.reading_changed(&[MediaGroupKey::Capture], desktop_entries, config, clock)
            }
            MediaMenuMessage::Player(bus, message) => self.group_update(
                MediaGroupKey::Player(bus.clone()),
                MediaMenuMessage::Player(bus, message),
                desktop_entries,
                config,
                clock,
            ),
            message @ MediaMenuMessage::Audio(_) => self.group_update(
                MediaGroupKey::Audio,
                message,
                desktop_entries,
                config,
                clock,
            ),
            message @ MediaMenuMessage::Capture(_) => self.group_update(
                MediaGroupKey::Capture,
                message,
                desktop_entries,
                config,
                clock,
            ),
            message @ MediaMenuMessage::VoiceDictation(_) => self.group_update(
                MediaGroupKey::VoiceDictation,
                message,
                desktop_entries,
                config,
                clock,
            ),
            MediaMenuMessage::Shared(shared) => {
                self.session_bus.adopt(&shared);
                self.system_bus.adopt(&shared);
                self.stored.update(&shared);
                let input = MediaInput {
                    audio_session: &self.audio_session,
                    camera_holders: &self.camera_holders,
                    player_media: &self.player_media,
                    desktop_entries,
                };
                change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                })
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        desktop_entries: &DesktopEntries,
    ) -> Subscription<MediaMenuMessage> {
        Subscription::batch([
            self.player_feeds(),
            AudioSession::subscription().map(MediaMenuMessage::AudioSession),
            source_subscription(CameraHoldersSource).map(MediaMenuMessage::CameraHolders),
            self.group_subscriptions(self.input(desktop_entries), config),
        ])
    }
}
