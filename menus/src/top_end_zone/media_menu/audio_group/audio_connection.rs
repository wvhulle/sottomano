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
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::{SnapshotSource, media_playback_audio::pipewire_audio::AudioState};
use sottomano_toml_config::Config;

use crate::group_indicators::{
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

const AUDIO_STATE_GLYPH: Phosphor = Phosphor::Waveform(Weight::Regular);

pub struct AudioConnection {
    pub state: IndicatorState,
}

impl PanelNode for AudioConnection {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, SubscribedSnapshot<AudioState>>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SubscribedSnapshot<AudioState>>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            audio: &'node SubscribedSnapshot<AudioState>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(audio).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(
            config: &Config,
            audio: &SubscribedSnapshot<AudioState>,
        ) -> Element<'node, NodeStateMessage> {
            match audio.failure() {
                Some(cause) => status_glyph(
                    IconGlyph::from(AUDIO_STATE_GLYPH),
                    cause.shown_status_look(),
                    config.theme.font.icon_size_px,
                ),
                None => IconGlyph::from(AUDIO_STATE_GLYPH)
                    .view(config.theme.font.icon_size_px, text_color),
            }
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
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

impl HoverCarded for AudioConnection {
    type CardInput<'input> = PlacedReading<'input, SubscribedSnapshot<AudioState>>;

    fn name(&self) -> NodeName {
        NodeName::fixed(AudioState::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let audio = input.reading;
        let sections = { audio.sections_described_by(|_| Vec::new()) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
