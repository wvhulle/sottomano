use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
};

use crate::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        indicator_drawing::IndicatorFace,
        panel_node::{Held, Indicator, PanelNode, Press, ValuePlace, ValueView},
    },
    panel_menus::media_menu::media_group::{MediaInteraction, MediaMessage, PlayerGroup},
};
mod confirm_button;
use corredo::press_actions::ConfirmStage;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, PressAction},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::media_playback_audio::mpris_players::{Command, Media};
use sottomano_toml_config::Config;

use super::{PlayerInteraction, player_interaction};
use crate::{
    group_indicators::indicator_drawing::NodeIcon,
    panel_menus::media_menu::media_group::session_buttons::confirm_button::configured_confirm_button,
};

pub struct StopButton<'model> {
    pub media: &'model Media,
}

impl<'model> PanelNode<'model> for StopButton<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Stop")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Stop(Activity::Off.weight()).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        }
    }
}

impl<'model> Indicator<'model> for StopButton<'model> {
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
                does: "stop playback",
                interaction: player_interaction(
                    &self.media.bus,
                    PlayerInteraction::Command(Command::Stop),
                ),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

pub struct QuitButton<'model> {
    pub player: PlayerGroup<'model>,
}

impl QuitButton<'_> {
    fn quit_does(&self) -> &'static str {
        match self.player.session.quit_button.stage {
            ConfirmStage::Armed => "confirm quitting the player",
            ConfirmStage::Idle => "quit the player",
        }
    }
}

impl<'model> PanelNode<'model> for QuitButton<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Quit")
    }
}

impl<'model> Indicator<'model> for QuitButton<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn press_actions(&self) -> Vec<PressAction> {
        vec![PressAction {
            gesture: MouseGesture::LeftClick,
            does: self.quit_does().into(),
        }]
    }

    fn pinning(&self, _config: &Config) -> IndicatorPinning {
        IndicatorPinning::Unpinnable
    }

    fn value_view(
        &self,
        _reading: &'model (),
        _face: &IndicatorFace,
        config: &'model Config,
        _place: ValuePlace,
        _clock: Clock,
    ) -> ValueView<'model, MediaInteraction> {
        let bus = self.player.media.bus.as_str();
        ValueView::Shown(
            configured_confirm_button(
                &self.player.session.quit_button,
                config,
                Phosphor::Power(Weight::Regular),
                PlayerInteraction::Quit,
                PlayerInteraction::CancelQuit,
            )
            .map(move |interaction| player_interaction(bus, interaction)),
        )
    }
}
