use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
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
    ai_usage_spend::llama_server_slots::DecodeRate, systemd_units_journal::ScopedSystemdUnit,
};
use sottomano_toml_config::Config;
use uom::si::frequency::hertz;

use super::{LlamaServerGroup, ServerSwitchPressed, server_readings::LlamaServerReadings};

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
    pub(crate) fn listed_sections() -> BTreeMap<GenerationRateSection, SectionNode<GenerationRate>>
    {
        BTreeMap::from([(
            GenerationRateSection::Throughput,
            SectionNode::<GenerationRate>::listed("Throughput", |node, input, _config, _clock| {
                input.servers[&node.unit].server.section(|server| {
                    SectionBody::from(dictionary_table(match server.generation_rate {
                        DecodeRate::Measured(rate) => {
                            Some(LabeledValue::new("Decoding", Quantity::token_rate(rate)))
                        }
                        DecodeRate::Unmeasured => None,
                    }))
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
                if server.busy_slots().next().is_some()
                    && matches!(server.generation_rate, DecodeRate::Measured(_)) =>
            {
                Presence::Listed
            }
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ServerSwitchPressed> {
        IconGlyph::from(Phosphor::Lightning(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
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
        match server.generation_rate {
            DecodeRate::Measured(rate) => ControlledValue::Uncontrolled(
                panel_figures(
                    &config.theme.font,
                    format!("{:.0} tok/s", rate.token_frequency.get::<hertz>()),
                )
                .into(),
            ),
            DecodeRate::Unmeasured => ControlledValue::Absent,
        }
    }
}
