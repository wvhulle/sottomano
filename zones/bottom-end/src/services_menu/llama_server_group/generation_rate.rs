use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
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
    indicator_keys::llama_server_indicators::LlamaServerKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    ai_usage_spend::{
        llama_server_slots::{LlamaServer, SampledTokenRate},
        token_quantities::TokenRate,
    },
    systemd_units_journal::ScopedSystemdUnit,
};
use sottomano_toml_config::Config;
use uom::si::frequency::hertz;

use super::{LlamaServerGroup, ServerSwitchPressed, server_readings::LlamaServerReadings};

#[derive(Debug, Clone, Copy, PartialEq)]
enum ShownSlotRate {
    Decoding(TokenRate),
    PromptProcessing(TokenRate),
}

impl Display for ShownSlotRate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (phase_prefix, rate) = match self {
            ShownSlotRate::Decoding(rate) => ("", rate),
            ShownSlotRate::PromptProcessing(rate) => ("prompt ", rate),
        };
        let tokens_per_second = rate.token_frequency.get::<hertz>();
        let decimal_places = usize::from(tokens_per_second < SINGLE_DIGIT_RATE_LIMIT);
        write!(
            formatter,
            "{phase_prefix}{tokens_per_second:.decimal_places$} tok/s"
        )
    }
}

const SINGLE_DIGIT_RATE_LIMIT: f64 = 10.0;

fn shown_slot_rate(server: &LlamaServer) -> Option<ShownSlotRate> {
    let measured_rate = |sampled_rate| match sampled_rate {
        SampledTokenRate::Measured(rate) => Some(rate),
        SampledTokenRate::Unmeasured => None,
    };
    let advancing = |rate: &TokenRate| rate.token_frequency.get::<hertz>() > 0.0;
    let decoding_rate = measured_rate(server.generation_rate);
    let ingesting_rate = measured_rate(server.prompt_processing_rate).filter(advancing);
    decoding_rate
        .filter(advancing)
        .map(ShownSlotRate::Decoding)
        .or(ingesting_rate.map(ShownSlotRate::PromptProcessing))
        .or(decoding_rate.map(ShownSlotRate::Decoding))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GenerationRateSection {
    Throughput,
}

pub struct GenerationRate {
    pub state: ChildState,
    pub title: String,
    pub unit: ScopedSystemdUnit,
    pub sections: BTreeMap<GenerationRateSection, SectionNode<GenerationRate>>,
}

impl GenerationRate {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Lightning(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<GenerationRateSection, SectionNode<GenerationRate>>
    {
        BTreeMap::from([(
            GenerationRateSection::Throughput,
            SectionNode::<GenerationRate>::listed("Throughput", |node, input, _config, _clock| {
                input.servers[&node.unit].server.section(|server| {
                    SectionBody::from(dictionary_table(
                        [
                            ("Decoding", server.generation_rate),
                            ("Prompt processing", server.prompt_processing_rate),
                        ]
                        .into_iter()
                        .filter_map(|(rate_label, sampled_rate)| match sampled_rate {
                            SampledTokenRate::Measured(rate) => {
                                Some(LabeledValue::new(rate_label, Quantity::token_rate(rate)))
                            }
                            SampledTokenRate::Unmeasured => None,
                        }),
                    ))
                })
            }),
        )])
    }
}

impl From<&LlamaServerKey> for GenerationRate {
    fn from(key: &LlamaServerKey) -> Self {
        Self {
            state: ChildState::default(),
            title: key.to_string(),
            unit: key.unit.clone(),
            sections: Self::listed_sections(),
        }
    }
}

impl Display for GenerationRate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl Index<GenerationRateSection> for GenerationRate {
    type Output = SectionNode<GenerationRate>;

    fn index(&self, section: GenerationRateSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GenerationRate {
    type ChildKey = GenerationRateSection;
    type Child = SectionNode<GenerationRate>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = ServerSwitchPressed;

    fn child_keys(&self) -> impl Iterator<Item = GenerationRateSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LlamaServerGroup> for GenerationRate {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LlamaServerReadings, _clock: Clock) -> Presence {
        match input.servers[&self.unit].running_server() {
            Some(server)
                if server.busy_slots().next().is_some() && shown_slot_rate(server).is_some() =>
            {
                Presence::Listed
            }
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn value<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ServerSwitchPressed> {
        let Some(server) = input.servers[&self.unit].server.get() else {
            return ControlledValue::Absent;
        };
        match shown_slot_rate(server) {
            Some(shown_rate) => ControlledValue::Uncontrolled(
                panel_figures(&config.theme.font, shown_rate.to_string()).into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
