use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, MissingCause, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::audio_indicators::AudioIndicatorKey,
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{
        AudioGraph, AudioGraphSource, DefaultChannel, DeviceDescription, UnchosenDefaults,
    },
};
use sottomano_toml_config::Config;

use super::{AudioGroup, AudioIndicatorMessage, AudioInput, AudioReading};

pub(super) fn unchosen_defaults(audio: &AudioReading) -> UnchosenDefaults {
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

fn default_device_text(channel: &DefaultChannel) -> String {
    match channel {
        DefaultChannel::Resolved(levels) => match &levels.device {
            DeviceDescription::Described(device) => device.clone(),
            DeviceDescription::Undescribed => "unnamed device".to_owned(),
        },
        DefaultChannel::Listing => "listing devices".to_owned(),
        DefaultChannel::NoDevice => "no device".to_owned(),
        DefaultChannel::Unchosen => "none chosen by the session manager".to_owned(),
    }
}

pub struct AudioConnection {
    pub state: ChildState,
    pub sections: BTreeMap<AudioConnectionSection, SectionNode<AudioConnection>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioConnectionSection {
    DefaultDevices,
}

impl Default for AudioConnection {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                AudioConnectionSection::DefaultDevices,
                SectionNode::<AudioConnection>::listed(
                    AudioGraphSource::NAME,
                    |_node, input, _config, _clock| {
                        input.graph.section(|graph| {
                            SectionBody::from(dictionary_table([
                                LabeledValue::new("Output", default_device_text(&graph.sink())),
                                LabeledValue::new("Input", default_device_text(&graph.source())),
                            ]))
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for AudioConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        AudioIndicatorKey::AudioConnection.fmt(formatter)
    }
}

impl Index<AudioConnectionSection> for AudioConnection {
    type Output = SectionNode<AudioConnection>;

    fn index(&self, section: AudioConnectionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AudioConnection {
    type ChildKey = AudioConnectionSection;
    type Child = SectionNode<AudioConnection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = AudioInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = AudioConnectionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<AudioGroup> for AudioConnection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: AudioInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.graph).presence(|graph| match graph.unchosen_defaults() {
            UnchosenDefaults::Neither => Presence::Unlisted,
            UnchosenDefaults::Output | UnchosenDefaults::Input | UnchosenDefaults::Both => {
                Presence::Listed
            }
        })
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Waveform(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, AudioIndicatorMessage> {
        let glyph = self.node_glyph();
        let size = config.theme.font.icon_size_px;
        if input.graph.failure().is_none()
            && unchosen_defaults(input.graph) == UnchosenDefaults::Neither
        {
            glyph.view(size, text_color)
        } else {
            status_glyph(glyph, MissingCause::Failed.status_look(), size)
        }
    }
    fn value<'node>(
        &'node self,
        input: AudioInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, AudioIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.graph).view(config, |graph| {
            match graph.unchosen_defaults() {
                UnchosenDefaults::Neither => Space::new().into(),
                unchosen => {
                    panel_text(&config.theme.font, unchosen_defaults_label(unchosen)).into()
                }
            }
        }))
    }
}
