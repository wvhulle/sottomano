use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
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

use super::{ComputeGroup, ComputeIndicatorMessage, ComputeInput};

fn package_draw(power: &CpuPower) -> Option<Power> {
    power
        .zones
        .iter()
        .filter(|zone| zone.name.starts_with("package"))
        .map(|zone| zone.draw)
        .reduce(|total, draw| total + draw)
}

pub struct CpuPowerDraw {
    pub state: ChildState,
    pub power: LatestSourceValue<CpuPowerSource>,
    pub sections: BTreeMap<CpuPowerDrawSection, SectionNode<CpuPowerDraw>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuPowerDrawSection {
    PowerZones,
}

impl Default for CpuPowerDraw {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            power: LatestSourceValue::default(),
            sections: BTreeMap::from([(
                CpuPowerDrawSection::PowerZones,
                SectionNode::<CpuPowerDraw>::listed(
                    CpuPowerSource::NAME,
                    CpuPowerDraw::power_zones_section,
                ),
            )]),
        }
    }
}

impl Display for CpuPowerDraw {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CPU power draw")
    }
}

impl CpuPowerDraw {
    fn power_zones_section(
        &self,
        _input: ComputeInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> Section {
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
                content: SectionContent::Table(dictionary_table(
                    power.zones.iter().map(|zone| {
                        LabeledValue::new(zone.name.clone(), Quantity::power(zone.draw))
                    }),
                )),
            }
        })
    }
}

impl Index<CpuPowerDrawSection> for CpuPowerDraw {
    type Output = SectionNode<CpuPowerDraw>;

    fn index(&self, section: CpuPowerDrawSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuPowerDraw {
    type ChildKey = CpuPowerDrawSection;
    type Child = SectionNode<CpuPowerDraw>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuPowerDrawSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuPowerDraw {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, _input: ComputeInput<'_>, _clock: Clock) -> Presence {
        match self.power.get().map(package_draw) {
            Some(Some(_)) => Presence::Listed,
            Some(None) | None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        IconGlyph::from(Phosphor::Lightning(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.power).view(config, |power| {
            match package_draw(power) {
                Some(draw) => panel_figures(
                    &config.theme.font,
                    format!("{:.1}", draw.into_format_args(watt, Abbreviation)),
                )
                .into(),
                None => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: ComputeIndicatorMessage,
        _input: ComputeInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        if let ComputeIndicatorMessage::Power(delivery) = message {
            self.power.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: ComputeInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ComputeIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(CpuPowerSource).map(ComputeIndicatorMessage::Power)
            }
        }
    }
}
