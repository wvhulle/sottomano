use iced::alignment::Horizontal;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    LlamaSlot, SlotAssignment, SlotTask, SlotWork,
};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Ratio, ratio::ratio};

use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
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

impl<'view> ContextFill<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            format!("{} context fill", self.server),
            Phosphor::Scroll(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Gauged {
                fill: self.fullest,
                live: self.fullest,
            },
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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
