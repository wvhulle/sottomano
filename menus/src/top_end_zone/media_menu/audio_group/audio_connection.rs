use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::{SnapshotSource, media_playback_audio::pipewire_audio::AudioState};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    node_tree::{
        IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
        Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const AUDIO_STATE_GLYPH: Phosphor = Phosphor::Waveform(Weight::Regular);

#[derive(Clone, Copy)]
pub struct AudioRowInput<'input> {
    pub audio: &'input SubscribedSnapshot<AudioState>,
    pub place: NodePlace,
}

pub struct AudioConnection {
    pub state: IndicatorState,
}

impl AudioConnection {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(AudioState::NAME)
    }

    #[must_use]
    pub fn presence(&self, audio: &SubscribedSnapshot<AudioState>) -> Presence {
        match NodeValue::from(audio) {
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn sections(&self, audio: &SubscribedSnapshot<AudioState>) -> Vec<Section> {
        audio.sections_described_by(|_| Vec::new())
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        audio: &SubscribedSnapshot<AudioState>,
    ) -> Element<'node, NodeStateMessage> {
        match audio.failure() {
            Some(cause) => status_glyph(
                IconGlyph::from(AUDIO_STATE_GLYPH),
                cause.shown_status_look(),
                config.theme.font.icon_size_px,
            ),
            None => {
                IconGlyph::from(AUDIO_STATE_GLYPH).view(config.theme.font.icon_size_px, text_color)
            }
        }
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        audio: &'node SubscribedSnapshot<AudioState>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(audio).view(config, |_| Space::new().into())
    }
}

impl PanelNode for AudioConnection {
    type Message = NodeStateMessage;
    type Input<'input> = AudioRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: AudioRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, input.audio))
                    .value(self.value_view(config, input.audio))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.audio))
                .value(self.value_view(config, input.audio))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.audio),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}
