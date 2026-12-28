use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use notulist_dictation_proxy::DictationEngine;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::voice_dictation_indicators::VoiceDictationIndicatorKey,
    localized_text::localized_quantities::{DisplayUnit, Quantity},
};
use sottomano_system_readings::{
    Source, voice_dictation_input::notulist_dbus_engine::NotulistEngineSource,
};
use sottomano_toml_config::Config;

use super::{
    VoiceDictationGroup, VoiceDictationReadings, VoiceIndicatorMessage, loaded_engine_section,
};

fn runtime_configuration_rows(engine: &DictationEngine) -> impl Iterator<Item = LabeledValue> {
    [
        Some(engine.inference_threads)
            .filter(|threads| *threads > 0)
            .map(Quantity::count)
            .map(|thread_count| LabeledValue::new("Threads", thread_count)),
        Some(LabeledValue::new(
            "Flash attention",
            if engine.flash_attention { "on" } else { "off" },
        )),
        Some(engine.retranscribe_interval_secs)
            .filter(|interval_secs| interval_secs.is_finite() && *interval_secs > 0.0)
            .map(|interval_secs| ValueCell::Duration(Duration::from_secs_f64(interval_secs)))
            .map(|retranscribe_interval| {
                LabeledValue::new("Re-transcribe every", retranscribe_interval)
            }),
        Some(engine.sample_rate_hz)
            .filter(|sample_rate| *sample_rate > 0)
            .map(|sample_rate| Quantity::measured(f64::from(sample_rate), DisplayUnit::Hertz, 0))
            .map(|sample_rate| LabeledValue::new("Sample rate", sample_rate)),
    ]
    .into_iter()
    .flatten()
}

fn runtime_configuration_section(engine: &DictationEngine) -> SectionBody {
    SectionBody::from(dictionary_table(runtime_configuration_rows(engine)))
}

pub struct RuntimeConfiguration {
    pub state: ChildState,
    pub sections: BTreeMap<RuntimeConfigurationSection, SectionNode<RuntimeConfiguration>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimeConfigurationSection {
    Engine,
}

impl Default for RuntimeConfiguration {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                RuntimeConfigurationSection::Engine,
                SectionNode::<RuntimeConfiguration>::listed(
                    NotulistEngineSource::NAME,
                    |_node, input, _config, _clock| {
                        input.engine.section(|engine| {
                            loaded_engine_section(engine, runtime_configuration_section)
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for RuntimeConfiguration {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        VoiceDictationIndicatorKey::RuntimeConfiguration.fmt(formatter)
    }
}

impl Index<RuntimeConfigurationSection> for RuntimeConfiguration {
    type Output = SectionNode<RuntimeConfiguration>;

    fn index(&self, section: RuntimeConfigurationSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for RuntimeConfiguration {
    type ChildKey = RuntimeConfigurationSection;
    type Child = SectionNode<RuntimeConfiguration>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent VoiceDictationReadings;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = RuntimeConfigurationSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VoiceDictationGroup> for RuntimeConfiguration {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &VoiceDictationReadings, _clock: Clock) -> Presence {
        match input.loaded_engine() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn icon<'node>(
        &'node self,
        _input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VoiceIndicatorMessage> {
        IconGlyph::from(Phosphor::SlidersHorizontal(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: &'node VoiceDictationReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VoiceIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&input.engine).view(config, |_| Space::new().into()),
        )
    }
}
