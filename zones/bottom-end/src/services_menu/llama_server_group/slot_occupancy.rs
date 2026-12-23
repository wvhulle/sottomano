use std::borrow::Cow;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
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
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    LlamaServer, LlamaServerSource, SlotWork,
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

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

impl PanelNode for SlotOccupancyRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<LlamaServerSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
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

        fn icon_view<'node>(
            config: &Config,
            server: &LlamaServer,
        ) -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::Stack(Weight::Regular).into(),
                occupancy_look(server),
                config.theme.font.icon_size_px,
            )
        }

        let Some(server) = from_parent.get() else {
            return Space::new().into();
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, server))
                    .value(value_view(config, server))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, server))
                .value(value_view(config, server))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, server),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for SlotOccupancyRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.title.clone()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let Some(server) = from_parent.get() else {
            return self.gestures(config, from_parent).hover_card(Vec::new());
        };
        let sections = {
            vec![from_parent.titled_section("Occupancy", |_| {
                SectionBody::from(dictionary_table([
                    LabeledValue::new("Processing", Quantity::count(busy_slots(server))),
                    LabeledValue::new("Slots", Quantity::count(server.slots.len())),
                ]))
            })]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
