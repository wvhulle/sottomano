use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::DesktopBuses;
use sottomano_toml_config::Config;

use super::{
    MediaMenu,
    audio_group::{AudioGroup, AudioMessage},
    media_group::{MediaInteraction, MediaMessage},
    voice_dictation_group::{
        VoiceDictationBusRequest, VoiceDictationGroup, VoiceDictationInteraction,
        VoiceDictationMessage,
    },
};
use crate::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    group_menus::group_source_demand::GroupSourceDemand,
    panel_menus::{
        menu_routing::{PanelMenusInteraction, PanelMenusMessage},
        menu_update::MenuUpdate,
    },
};

#[derive(Debug)]
pub enum MediaMenuMessage {
    Media(MediaMessage),
    VoiceDictation(Box<VoiceDictationMessage>),
    Audio(AudioMessage),
}

#[derive(Debug, Clone)]
pub enum MediaMenuInteraction {
    Media(MediaInteraction),
    VoiceDictation(VoiceDictationInteraction),
    Audio(AudioMessage),
}

impl MediaMenu {
    pub fn update(
        &mut self,
        message: MediaMenuMessage,
        clock: Clock,
        config: &Config,
    ) -> MenuUpdate<MediaMenuMessage> {
        match message {
            MediaMenuMessage::Media(delivery) => {
                MenuUpdate::from(self.media_group.update(delivery, clock))
                    .map(MediaMenuMessage::Media)
            }
            MediaMenuMessage::VoiceDictation(delivery) => {
                MenuUpdate::from(self.voice_dictation_group.update(
                    *delivery,
                    clock,
                    &config.panel_menus.media.voice_dictation.sounds,
                ))
                .map(|message| MediaMenuMessage::VoiceDictation(Box::new(message)))
            }
            MediaMenuMessage::Audio(delivery) => {
                MenuUpdate::from(self.audio_group.update(delivery, clock))
                    .map(MediaMenuMessage::Audio)
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: MediaMenuInteraction,
        config: &Config,
        clock: Clock,
    ) -> MenuUpdate<MediaMenuMessage> {
        match interaction {
            MediaMenuInteraction::Media(interaction) => {
                MenuUpdate::from(self.media_group.interact(interaction, clock))
                    .map(MediaMenuMessage::Media)
            }
            MediaMenuInteraction::VoiceDictation(interaction) => MenuUpdate::from(
                self.voice_dictation_group
                    .interact(interaction, config, clock),
            )
            .map(|message| MediaMenuMessage::VoiceDictation(Box::new(message))),
            MediaMenuInteraction::Audio(interaction) => {
                MenuUpdate::from(self.audio_group.update(interaction, clock))
                    .map(MediaMenuMessage::Audio)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<MediaMenuMessage> {
        Subscription::batch([AudioGroup::subscription(config).map(MediaMenuMessage::Audio)])
    }

    pub fn bus_subscription(
        &self,
        buses: &DesktopBuses,
        config: &Config,
        source_demand: impl Fn(IndicatorGroupFamily) -> GroupSourceDemand,
    ) -> Subscription<MediaMenuMessage> {
        Subscription::batch([
            self.media_group
                .subscription(
                    buses,
                    &config.panel_menus.media.media.lyrics,
                    &source_demand(IndicatorGroupFamily::Media),
                )
                .map(MediaMenuMessage::Media),
            self.voice_dictation_group
                .subscription(buses)
                .map(|message| MediaMenuMessage::VoiceDictation(Box::new(message))),
        ])
    }
}

#[derive(Debug, Clone, Copy)]
pub enum MediaMenuBusRequest {
    VoiceDictation(VoiceDictationBusRequest),
}

impl TryFrom<MediaMenuInteraction> for MediaMenuBusRequest {
    type Error = MediaMenuInteraction;

    fn try_from(interaction: MediaMenuInteraction) -> Result<Self, Self::Error> {
        match interaction {
            MediaMenuInteraction::VoiceDictation(VoiceDictationInteraction::OnBuses(request)) => {
                Ok(Self::VoiceDictation(request))
            }
            local => Err(local),
        }
    }
}

impl MediaMenu {
    pub fn on_buses(
        &mut self,
        request: MediaMenuBusRequest,
        buses: &DesktopBuses,
    ) -> MenuUpdate<MediaMenuMessage> {
        match request {
            MediaMenuBusRequest::VoiceDictation(request) => {
                MenuUpdate::from(VoiceDictationGroup::on_buses(request, buses))
                    .map(|message| MediaMenuMessage::VoiceDictation(Box::new(message)))
            }
        }
    }
}

impl From<MediaMenuInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MediaMenuInteraction) -> Self {
        IndicatorGroupInteraction::from(PanelMenusInteraction::Media(interaction))
    }
}

impl From<MediaInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MediaInteraction) -> Self {
        IndicatorGroupInteraction::from(MediaMenuInteraction::Media(interaction))
    }
}

impl From<VoiceDictationInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VoiceDictationInteraction) -> Self {
        IndicatorGroupInteraction::from(MediaMenuInteraction::VoiceDictation(interaction))
    }
}

impl From<AudioMessage> for IndicatorGroupInteraction {
    fn from(interaction: AudioMessage) -> Self {
        IndicatorGroupInteraction::from(MediaMenuInteraction::Audio(interaction))
    }
}

impl From<MediaMessage> for PanelMenusMessage {
    fn from(message: MediaMessage) -> Self {
        PanelMenusMessage::Media(MediaMenuMessage::Media(message))
    }
}

impl From<VoiceDictationMessage> for PanelMenusMessage {
    fn from(message: VoiceDictationMessage) -> Self {
        PanelMenusMessage::Media(MediaMenuMessage::VoiceDictation(Box::new(message)))
    }
}

impl From<AudioMessage> for PanelMenusMessage {
    fn from(message: AudioMessage) -> Self {
        PanelMenusMessage::Media(MediaMenuMessage::Audio(message))
    }
}
