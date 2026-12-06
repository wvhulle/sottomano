use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{
        IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupInstance, NodeName,
    },
};
use sottomano_system_readings::media_playback_audio::mpris_players::mpris_player_name;
use sottomano_toml_config::Config;

use super::{MediaInteraction, MediaMessage};
use crate::{
    group_indicators::{
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
        snapshot_absence::{AbsenceCause, AbsentSource},
    },
    panel_menus::media_menu::media_group::Media,
};

pub(super) fn unreadable_player_glyph() -> IconGlyph {
    Phosphor::MusicNotes(Weight::Regular).into()
}

pub struct PlayerFailure<'model> {
    pub bus: &'model str,
    pub read_failure: &'model AbsenceCause<Media>,
}

impl<'model> PanelNode<'model> for PlayerFailure<'model> {
    type Message = MediaMessage;
    type Interaction = MediaInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::Named(mpris_player_name(self.bus).to_owned().into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![self.headline().into()]
    }
}

impl<'model> IndicatorGroup<'model> for PlayerFailure<'model> {
    type Headline = ErasedIndicator<AbsentSource<'model, Media>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity {
            family: IndicatorGroupFamily::Media,
            instance: IndicatorGroupInstance::Session {
                durable: mpris_player_name(self.bus).to_owned().into(),
                session: self.bus.to_owned().into(),
            },
        }
    }

    fn headline(&self) -> ErasedIndicator<AbsentSource<'model, Media>> {
        ErasedIndicator(AbsentSource {
            cause: self.read_failure,
            glyph: unreadable_player_glyph(),
        })
    }
}
