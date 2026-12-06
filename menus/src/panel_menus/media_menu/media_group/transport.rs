use corredo::press_actions::MouseGesture;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::Section,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, LoopMode, Media, PlayerSetting, QueueOrder, Status,
};

use super::{MediaInteraction, MediaMessage, PlayerInteraction, player_interaction};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::{Config, media_menu::media_group::NodeName},
};

struct TransportButton {
    name: &'static str,
    glyph: Phosphor,
    state: StatusLook,
    does: &'static str,
    command: Command,
}

fn shuffle_button(media: &Media) -> Option<TransportButton> {
    let PlayerSetting::Controllable(queue_order) = media.queue_order else {
        return None;
    };
    let state = StatusLook::from(queue_order);
    Some(TransportButton {
        name: "Shuffle",
        glyph: Phosphor::Shuffle(state.activity.weight()),
        state,
        does: match queue_order {
            QueueOrder::Shuffled => "play in order",
            QueueOrder::InOrder => "shuffle the queue",
        },
        command: Command::SetQueueOrder(queue_order.flipped()),
    })
}

fn previous_button(media: &Media) -> Option<TransportButton> {
    (media.capabilities.go_previous == CommandOffer::Offered).then_some(TransportButton {
        name: "Previous track",
        glyph: Phosphor::SkipBack(Weight::Fill),
        state: StatusLook::default(),
        does: "go to the previous track",
        command: Command::Previous,
    })
}

fn play_or_pause_button(media: &Media) -> Option<TransportButton> {
    let (offered, glyph, does, command) = match media.status {
        Status::Playing => (
            media.capabilities.pause,
            Phosphor::PauseCircle(Weight::Fill),
            "pause",
            Command::Pause,
        ),
        Status::Paused | Status::Stopped => (
            media.capabilities.play,
            Phosphor::PlayCircle(Weight::Fill),
            "play",
            Command::Play,
        ),
    };
    (offered == CommandOffer::Offered).then_some(TransportButton {
        name: "Play or pause",
        glyph,
        state: StatusLook::default(),
        does,
        command,
    })
}

fn next_button(media: &Media) -> Option<TransportButton> {
    (media.capabilities.go_next == CommandOffer::Offered).then_some(TransportButton {
        name: "Next track",
        glyph: Phosphor::SkipForward(Weight::Fill),
        state: StatusLook::default(),
        does: "skip to the next track",
        command: Command::Next,
    })
}

fn loop_button(media: &Media) -> Option<TransportButton> {
    let PlayerSetting::Controllable(mode) = media.loop_mode else {
        return None;
    };
    let state = StatusLook::from(mode);
    Some(TransportButton {
        name: "Loop",
        glyph: match mode {
            LoopMode::Off | LoopMode::Playlist => Phosphor::Repeat(state.activity.weight()),
            LoopMode::Track => Phosphor::RepeatOnce(state.activity.weight()),
        },
        state,
        does: match mode.cycled() {
            LoopMode::Off => "stop looping",
            LoopMode::Playlist => "loop the playlist",
            LoopMode::Track => "loop this track",
        },
        command: Command::SetLoopMode(mode.cycled()),
    })
}

pub(super) fn transport_buttons(media: &Media) -> impl Iterator<Item = TransportControl<'_>> {
    let bus = media.bus.as_str();
    [
        shuffle_button(media),
        previous_button(media),
        play_or_pause_button(media),
        next_button(media),
        loop_button(media),
    ]
    .into_iter()
    .flatten()
    .map(move |button| TransportControl { button, bus })
}

pub struct TransportControl<'model> {
    button: TransportButton,
    bus: &'model str,
}

impl<'model> PanelNode<'model> for TransportControl<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.button.name)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.button.glyph.into())
    }

    fn status(&self) -> StatusLook {
        self.button.state
    }
}

impl<'model> Indicator<'model> for TransportControl<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, MediaInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: self.button.does,
                interaction: player_interaction(
                    self.bus,
                    PlayerInteraction::Command(self.button.command.clone()),
                ),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
