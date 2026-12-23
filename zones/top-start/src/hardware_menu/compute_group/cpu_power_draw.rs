use std::sync::Arc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction, NodeStateMessage,
    NodeValue, PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::cpu_power_draw::{CpuPower, CpuPowerSource},
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

pub(super) const CPU_POWER_DRAW_NAME: &str = "CPU power draw";

fn package_draw(power: &CpuPower) -> Option<Power> {
    power
        .zones
        .iter()
        .filter(|zone| zone.name.starts_with("package"))
        .map(|zone| zone.draw)
        .reduce(|total, draw| total + draw)
}

pub struct CpuPowerDraw {
    pub power: LatestSourceValue<CpuPowerSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CpuPowerDrawMessage {
    Power(Result<Arc<CpuPower>, <CpuPowerSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuPowerDrawMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuPowerDrawMessage::State(message)
    }
}

impl CpuPowerDraw {
    pub fn presence(&self) -> Presence {
        match self.power.get().map(package_draw) {
            Some(Some(_)) => Presence::Listed,
            Some(None) | None => Presence::Unlisted,
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, CpuPowerDrawMessage> {
        NodeValue::from(&self.power).view(config, |power| match package_draw(power) {
            Some(draw) => panel_figures(
                &config.theme.font,
                format!("{:.1}", draw.into_format_args(watt, Abbreviation)),
            )
            .into(),
            None => Space::new().into(),
        })
    }
}

impl PanelNode for CpuPowerDraw {
    type Message = CpuPowerDrawMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuPowerDrawMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, CpuPowerDrawMessage> {
            IconGlyph::from(Phosphor::Lightning(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: CpuPowerDrawMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CpuPowerDrawMessage> {
        match message {
            CpuPowerDrawMessage::Power(delivery) => {
                self.power.receive_polled(delivery, clock);
                NodeAction::None
            }
            CpuPowerDrawMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CpuPowerDrawMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                polled_subscription(CpuPowerSource).map(CpuPowerDrawMessage::Power)
            }
        }
    }
}

impl CardedNode for CpuPowerDraw {
    fn name(&self) -> NodeName {
        NodeName::fixed(CPU_POWER_DRAW_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.power.section(|power| {
                if power.zones.is_empty() {
                    return SectionBody {
                        caption: Caption::Uncaptioned,
                        content: SectionContent::Paragraph("no RAPL zones readable".into()),
                    };
                }
                SectionBody {
                    caption: Caption::Captioned(
                        "package covers the whole CPU die, core and uncore are parts of it, dram \
                         reports it."
                            .into(),
                    ),
                    content: SectionContent::Table(dictionary_table(power.zones.iter().map(
                        |zone| LabeledValue::new(zone.name.clone(), Quantity::power(zone.draw)),
                    ))),
                }
            })
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
