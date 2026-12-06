mod confirm_button;
use corredo::press_actions::ConfirmStage;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{Gesture, MouseGesture, PressAction},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, Media, Status,
};
use sottomano_toml_config::Config;

use super::{PlayerInteraction, PlayerSession, lifted_to_player, player_interaction};
use crate::{
    group_indicators::{group_indicator::GroupIndicator, indicator_drawing::IndicatorIcon},
    panel_menus::media_menu::media_group::session_button_indicator::confirm_button::configured_confirm_button,
};

fn stop_indicator(media: &Media) -> Option<GroupIndicator<'_>> {
    let offers_stop =
        media.capabilities.stop == CommandOffer::Offered && media.status != Status::Stopped;
    offers_stop.then(|| {
        let state = StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        };
        GroupIndicator::glyph_only("Stop", Phosphor::Stop(state.activity.weight()).into())
            .with_status_look(state)
            .on_press(
                "stop playback",
                player_interaction(&media.bus, PlayerInteraction::Command(Command::Stop)),
            )
    })
}

fn quit_indicator<'view>(
    config: &'view Config,
    media: &'view Media,
    session: &'view PlayerSession,
) -> Option<GroupIndicator<'view>> {
    (media.capabilities.quit == CommandOffer::Offered).then(|| {
        let bus = media.bus.as_str();
        let quit_does = match session.quit_button.stage {
            ConfirmStage::Armed => "confirm quitting the player",
            ConfirmStage::Idle => "quit the player",
        };
        let quit_gesture =
            Gesture::new(MouseGesture::LeftClick, quit_does, PlayerInteraction::Quit);
        let quit_action = PressAction::from(&quit_gesture);
        GroupIndicator::composed(
            "Quit",
            IndicatorIcon::Absent,
            move || {
                lifted_to_player(
                    bus,
                    configured_confirm_button(
                        &session.quit_button,
                        config,
                        Phosphor::Power(Weight::Regular),
                        quit_gesture.handler.clone(),
                        PlayerInteraction::CancelQuit,
                    ),
                )
            },
            Box::new(|_| Vec::new()),
        )
        .with_button_actions([quit_action])
    })
}

pub(super) fn session_button_indicators<'view>(
    config: &'view Config,
    media: &'view Media,
    session: &'view PlayerSession,
) -> impl Iterator<Item = GroupIndicator<'view>> {
    stop_indicator(media)
        .into_iter()
        .chain(quit_indicator(config, media, session))
}
