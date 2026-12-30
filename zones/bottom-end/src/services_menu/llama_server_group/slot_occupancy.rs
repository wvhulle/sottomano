use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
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
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    ai_usage_spend::llama_server_slots::{LlamaServer, SlotWork},
    systemd_units_journal::ScopedSystemdUnit,
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::{LlamaServerGroup, ServerSwitchPressed, server_readings::LlamaServerReadings};

fn busy_slots(server: &LlamaServer) -> usize {
    server
        .slots
        .iter()
        .filter(|slot| slot.work == SlotWork::Processing)
        .count()
}

fn occupancy_look(server: &LlamaServer) -> StatusLook {
    match busy_slots(server) {
        0 => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        _ => StatusLook::default(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotOccupancySection {
    Occupancy,
}

pub struct SlotOccupancy {
    pub state: ChildState,
    pub title: String,
    pub unit: ScopedSystemdUnit,
    pub sections: BTreeMap<SlotOccupancySection, SectionNode<SlotOccupancy>>,
}

impl SlotOccupancy {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Stack(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<SlotOccupancySection, SectionNode<SlotOccupancy>> {
        BTreeMap::from([(
            SlotOccupancySection::Occupancy,
            SectionNode::<SlotOccupancy>::listed("Occupancy", |node, input, _config, _clock| {
                input.servers[&node.unit].server.section(|server| {
                    SectionBody::from(dictionary_table([
                        LabeledValue::new("Processing", Quantity::count(busy_slots(server))),
                        LabeledValue::new("Slots", Quantity::count(server.slots.len())),
                    ]))
                })
            }),
        )])
    }
}

impl From<&LlamaServerKey> for SlotOccupancy {
    fn from(key: &LlamaServerKey) -> Self {
        Self {
            state: ChildState::default(),
            title: key.to_string(),
            unit: key.unit.clone(),
            sections: Self::listed_sections(),
        }
    }
}

impl Display for SlotOccupancy {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl Index<SlotOccupancySection> for SlotOccupancy {
    type Output = SectionNode<SlotOccupancy>;

    fn index(&self, section: SlotOccupancySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SlotOccupancy {
    type ChildKey = SlotOccupancySection;
    type Child = SectionNode<SlotOccupancy>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = ServerSwitchPressed;

    fn child_keys(&self) -> impl Iterator<Item = SlotOccupancySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LlamaServerGroup> for SlotOccupancy {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LlamaServerReadings, _clock: Clock) -> Presence {
        match input.servers[&self.unit].running_server() {
            Some(server) if !server.slots.is_empty() => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ServerSwitchPressed> {
        let look = input.servers[&self.unit]
            .server
            .get()
            .map_or_else(StatusLook::default, occupancy_look);
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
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
        match server.slots.len() {
            0 => ControlledValue::Absent,
            slot_count => ControlledValue::Uncontrolled(
                Gauge::new(
                    Ratio::new::<ratio>(busy_slots(server) as f64 / slot_count as f64),
                    occupancy_look(server),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
            ),
        }
    }
}
