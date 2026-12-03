use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{LlamaSlot, SlotWork};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Ratio, ratio::ratio};

use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

pub struct SlotOccupancy<'view> {
    pub slots: &'view [LlamaSlot],
    pub server: &'view str,
}

impl<'view> SlotOccupancy<'view> {
    fn busy(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.work == SlotWork::Processing)
            .count()
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn indicator(self) -> GroupIndicator<'view> {
        let busy = self.busy();
        let fill = Ratio::new::<ratio>(busy as f64 / self.slots.len() as f64);
        let state = if busy > 0 {
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            }
        } else {
            IndicatorState {
                activity: Activity::Off,
                severity: Severity::Normal,
            }
        };
        GroupIndicator::glyph_only(
            format!("{} busy slots", self.server),
            Phosphor::Stack(Weight::Regular).into(),
            state,
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{}/{}", busy, self.slots.len())),
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Occupancy",
            dictionary_table([
                LabeledValue::new("Processing", Quantity::count(self.busy())),
                LabeledValue::new("Slots", Quantity::count(self.slots.len())),
            ]),
        )]
    }
}
