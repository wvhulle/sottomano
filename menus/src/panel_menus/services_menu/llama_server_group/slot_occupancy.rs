use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{LlamaSlot, SlotWork};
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

pub struct SlotOccupancy<'view> {
    pub slots: &'view [LlamaSlot],
    pub server: &'view str,
}

impl SlotOccupancy<'_> {
    fn busy(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.work == SlotWork::Processing)
            .count()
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

impl<'model> PanelNode<'model> for SlotOccupancy<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        let _busy = self.busy();
        NodeName::Named(Cow::from(format!("{} busy slots", self.server)))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Stack(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let busy = self.busy();
        let state = if busy > 0 {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        };
        let status_look: StatusLook = state;
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for SlotOccupancy<'model> {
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
        let busy = self.busy();
        let fill = Ratio::new::<ratio>(busy as f64 / self.slots.len() as f64);
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{}/{}", busy, self.slots.len())),
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            badge: ReadoutBadge::Unbadged,
        }
    }
}
