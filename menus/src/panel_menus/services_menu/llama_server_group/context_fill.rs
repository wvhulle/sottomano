use std::borrow::Cow;

use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    LlamaSlot, SlotAssignment, SlotTask, SlotWork,
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

fn context_fill(task: &SlotTask, context: u32) -> Ratio {
    Ratio::new::<ratio>(f64::from(task.tokens()) / f64::from(context))
}

#[derive(Clone, Copy)]
pub struct ContextFill<'view> {
    pub slots: &'view [LlamaSlot],
    pub fullest: Ratio,
    pub server: &'view str,
}

impl<'view> ContextFill<'view> {
    pub fn fullest_busy_slot(slots: &'view [LlamaSlot], server: &'view str) -> Option<Self> {
        let fullest = slots
            .iter()
            .filter(|slot| slot.work == SlotWork::Processing)
            .filter_map(|slot| match slot.task {
                SlotAssignment::Assigned(task) => Some(context_fill(&task, slot.context)),
                SlotAssignment::Unassigned => None,
            })
            .max_by(|left, right| left.value.total_cmp(&right.value))?;
        Some(Self {
            slots,
            fullest,
            server,
        })
    }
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
                SlotAssignment::Assigned(task) => {
                    format!("{} / {}", task.tokens(), slot.context).into()
                }
                SlotAssignment::Unassigned => ValueCell::Blank,
            },
            match slot.task {
                SlotAssignment::Assigned(task) => {
                    Quantity::share(context_fill(&task, slot.context)).into()
                }
                SlotAssignment::Unassigned => ValueCell::Blank,
            },
        ],
    )
}

impl ContextFill<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Slots",
            headed_table(
                [
                    ColumnHeading::titled("State").align_x(Horizontal::Left),
                    ColumnHeading::titled("Tokens"),
                    ColumnHeading::titled("Fill"),
                ],
                self.slots.iter().map(slot_record),
            ),
        )]
    }
}

impl<'model> PanelNode<'model> for ContextFill<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from(format!("{} context fill", self.server)))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Scroll(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for ContextFill<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Gauged {
                fill: self.fullest,
                live: self.fullest,
            },
            badge: ReadoutBadge::Unbadged,
        }
    }
}
