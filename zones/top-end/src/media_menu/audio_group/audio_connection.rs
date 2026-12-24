use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, MissingCause, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{
        AudioGraph, AudioGraphSource, DeviceDescription, UnchosenDefaults,
    },
};
use sottomano_toml_config::Config;

use crate::media_menu::audio_group::DefaultChannel;

const AUDIO_STATE_GLYPH: Phosphor = Phosphor::Waveform(Weight::Regular);

#[must_use]
pub fn unchosen_defaults(audio: &LatestSourceValue<AudioGraphSource>) -> UnchosenDefaults {
    audio
        .get()
        .map_or(UnchosenDefaults::Neither, AudioGraph::unchosen_defaults)
}

fn unchosen_defaults_label(unchosen: UnchosenDefaults) -> &'static str {
    match unchosen {
        UnchosenDefaults::Neither => "defaults chosen",
        UnchosenDefaults::Output => "no default output",
        UnchosenDefaults::Input => "no default input",
        UnchosenDefaults::Both => "no default output or input",
    }
}

#[must_use]
pub fn presence_of_audio_connection(audio: &LatestSourceValue<AudioGraphSource>) -> Presence {
    NodeValue::from(audio).presence(|graph| match graph.unchosen_defaults() {
        UnchosenDefaults::Neither => Presence::Unlisted,
        UnchosenDefaults::Output | UnchosenDefaults::Input | UnchosenDefaults::Both => {
            Presence::Listed
        }
    })
}

pub struct AudioConnection {
    pub state: IndicatorState,
}

impl PanelNode for AudioConnection {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<AudioGraphSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            audio: &'node LatestSourceValue<AudioGraphSource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(audio).view(config, |graph| match graph.unchosen_defaults() {
                UnchosenDefaults::Neither => Space::new().into(),
                unchosen => {
                    panel_text(&config.theme.font, unchosen_defaults_label(unchosen)).into()
                }
            })
        }

        fn icon_view<'node>(
            config: &Config,
            audio: &LatestSourceValue<AudioGraphSource>,
        ) -> Element<'node, NodeStateMessage> {
            let failed = status_glyph(
                IconGlyph::from(AUDIO_STATE_GLYPH),
                MissingCause::Failed.status_look(),
                config.theme.font.icon_size_px,
            );
            if audio.failure().is_some() {
                return failed;
            }
            match unchosen_defaults(audio) {
                UnchosenDefaults::Neither => IconGlyph::from(AUDIO_STATE_GLYPH)
                    .view(config.theme.font.icon_size_px, text_color),
                UnchosenDefaults::Output | UnchosenDefaults::Input | UnchosenDefaults::Both => {
                    failed
                }
            }
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for AudioConnection {
    fn name(&self) -> NodeName {
        NodeName::fixed(AudioGraphSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let audio = from_parent;
        let device_text = |channel: &DefaultChannel| match channel {
            DefaultChannel::Resolved(levels) => match &levels.device {
                DeviceDescription::Described(device) => device.clone(),
                DeviceDescription::Undescribed => "unnamed device".to_owned(),
            },
            DefaultChannel::Listing => "listing devices".to_owned(),
            DefaultChannel::NoDevice => "no device".to_owned(),
            DefaultChannel::Unchosen => "none chosen by the session manager".to_owned(),
        };
        self.gestures(config, from_parent)
            .hover_card([audio.section(|audio_state| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Output", device_text(&audio_state.sink())),
                    LabeledValue::new("Input", device_text(&audio_state.source())),
                ]))
            })])
    }
}
