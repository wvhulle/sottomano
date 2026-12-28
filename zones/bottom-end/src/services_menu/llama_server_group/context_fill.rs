use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, alignment::Horizontal};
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
        hover_card_body::{SectionBody, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_keys::llama_server_indicators::LlamaServerKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    ai_usage_spend::llama_server_slots::{LlamaSlot, SlotAssignment, SlotWork},
    systemd_units_journal::ScopedSystemdUnit,
};
use sottomano_toml_config::Config;
use uom::si::f64::Ratio;

use super::{LlamaServerGroup, ServerSwitchPressed, server_readings::LlamaServerReadings};

fn fullest_busy_slot(slots: &[LlamaSlot]) -> Option<Ratio> {
    slots
        .iter()
        .filter(|slot| slot.work == SlotWork::Processing)
        .filter_map(|slot| match slot.task {
            SlotAssignment::Assigned(task) => Some(task.tokens().filled_share(slot.context)),
            SlotAssignment::Unassigned => None,
        })
        .max_by(|left, right| left.value.total_cmp(&right.value))
}

fn slot_record(slot: &LlamaSlot) -> TableRecord<3> {
    TableRecord::with_cells(
        slot.id.to_string(),
        [
            match slot.work {
                SlotWork::Processing => "processing",
                SlotWork::Idle => "idle",
            }
            .into(),
            match slot.task {
                SlotAssignment::Assigned(task) => format!(
                    "{} / {}",
                    task.tokens().token_total,
                    slot.context.token_total
                )
                .into(),
                SlotAssignment::Unassigned => ValueCell::Blank,
            },
            match slot.task {
                SlotAssignment::Assigned(task) => {
                    Quantity::share(task.tokens().filled_share(slot.context)).into()
                }
                SlotAssignment::Unassigned => ValueCell::Blank,
            },
        ],
    )
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextFillSection {
    Slots,
}

pub struct ContextFill {
    pub state: ChildState,
    pub title: String,
    pub unit: ScopedSystemdUnit,
    pub sections: BTreeMap<ContextFillSection, SectionNode<ContextFill>>,
}

impl ContextFill {
    pub(crate) fn listed_sections() -> BTreeMap<ContextFillSection, SectionNode<ContextFill>> {
        BTreeMap::from([(
            ContextFillSection::Slots,
            SectionNode::<ContextFill>::listed("Slots", |node, input, _config, _clock| {
                input.servers[&node.unit].server.section(|server| {
                    SectionBody::from(headed_table(
                        [
                            ColumnHeading::titled("State").align_x(Horizontal::Left),
                            ColumnHeading::titled("Tokens"),
                            ColumnHeading::titled("Fill"),
                        ],
                        server.slots.iter().map(slot_record),
                    ))
                })
            }),
        )])
    }
}

impl From<&LlamaServerKey> for ContextFill {
    fn from(key: &LlamaServerKey) -> Self {
        Self {
            state: ChildState::default(),
            title: key.to_string(),
            unit: key.unit.clone(),
            sections: Self::listed_sections(),
        }
    }
}

impl Display for ContextFill {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.title)
    }
}

impl Index<ContextFillSection> for ContextFill {
    type Output = SectionNode<ContextFill>;

    fn index(&self, section: ContextFillSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ContextFill {
    type ChildKey = ContextFillSection;
    type Child = SectionNode<ContextFill>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent LlamaServerReadings;
    type Message = ServerSwitchPressed;

    fn child_keys(&self) -> impl Iterator<Item = ContextFillSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LlamaServerGroup> for ContextFill {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &LlamaServerReadings, _clock: Clock) -> Presence {
        match input.servers[&self.unit].running_server() {
            Some(server) if fullest_busy_slot(&server.slots).is_some() => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: &'node LlamaServerReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ServerSwitchPressed> {
        IconGlyph::from(Phosphor::Scroll(Weight::Regular))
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
        match fullest_busy_slot(&server.slots) {
            Some(fullest) => ControlledValue::Uncontrolled(
                Gauge::new(
                    fullest,
                    StatusLook::default(),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
