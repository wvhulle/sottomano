use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, alignment::Horizontal, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::ai_usage_spend::llama_server_slots::{
    LlamaServer, LlamaSlot, SlotAssignment, SlotTask, SlotWork,
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

fn context_fill(task: &SlotTask, context: u32) -> Ratio {
    Ratio::new::<ratio>(f64::from(task.tokens()) / f64::from(context))
}

pub fn fullest_busy_slot(slots: &[LlamaSlot]) -> Option<Ratio> {
    slots
        .iter()
        .filter(|slot| slot.work == SlotWork::Processing)
        .filter_map(|slot| match slot.task {
            SlotAssignment::Assigned(task) => Some(context_fill(&task, slot.context)),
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

pub struct ContextFillRow {
    pub title: String,
    pub state: IndicatorState,
}

impl ContextFillRow {}

impl PanelNode for ContextFillRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LlamaServer;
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
            match fullest_busy_slot(&server.slots) {
                Some(fullest) => Gauge::new(
                    fullest,
                    StatusLook::default(),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                None => Space::new().into(),
            }
        }

        fn icon_view<'node>(
            config: &Config,
            _server: &LlamaServer,
        ) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Scroll(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title.clone())
                    .icon(move |_engagement| icon_view(config, from_parent))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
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

impl CardedNode for ContextFillRow {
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
        let server = from_parent;
        let sections = 'sections: {
            if server.slots.is_empty() {
                break 'sections Vec::new();
            }
            vec![Section {
                title: "Slots",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(headed_table(
                    [
                        ColumnHeading::titled("State").align_x(Horizontal::Left),
                        ColumnHeading::titled("Tokens"),
                        ColumnHeading::titled("Fill"),
                    ],
                    server.slots.iter().map(slot_record),
                )),
            }]
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
