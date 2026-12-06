use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{LlamaServer, SlotWork};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::LlamaServerInput;
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode},
};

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

pub struct SlotOccupancyRow {
    pub title: String,
    pub state: IndicatorState,
}

impl SlotOccupancyRow {
    pub fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    pub fn sections(&self, server: &LlamaServer) -> Vec<Section> {
        vec![Section::new(
            "Occupancy",
            dictionary_table([
                LabeledValue::new("Processing", Quantity::count(busy_slots(server))),
                LabeledValue::new("Slots", Quantity::count(server.slots.len())),
            ]),
        )]
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        server: &LlamaServer,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            Phosphor::Stack(Weight::Regular).into(),
            occupancy_look(server),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        server: &'node LlamaServer,
    ) -> Element<'node, NodeStateMessage> {
        match server.slots.len() {
            0 => Space::new().into(),
            slot_count => Gauge::new(
                Ratio::new::<ratio>(busy_slots(server) as f64 / slot_count as f64),
                occupancy_look(server),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into(),
        }
    }
}

impl PanelNode for SlotOccupancyRow {
    type Message = NodeStateMessage;
    type Input<'input> = LlamaServerInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LlamaServerInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| self.icon_view(config, input.server))
                    .value(self.value_view(config, input.server))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, input.server))
                .value(self.value_view(config, input.server))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.server),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
