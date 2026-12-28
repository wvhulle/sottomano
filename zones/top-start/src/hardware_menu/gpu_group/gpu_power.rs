use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuPowerDraw, GpuPowerLimit, GpuPowerReading, GpuSnapshotSource,
    },
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Power, power::watt},
};

use super::gpu_card::{GpuCard, GpuIndicatorMessage, GpuInput};

fn watt_text(power: Power) -> String {
    format!("{:.0}", power.into_format_args(watt, Abbreviation))
}

pub fn gpu_power_section(power: &GpuPowerDraw) -> SectionBody {
    SectionBody::from(dictionary_table(
        [
            Some(LabeledValue::new(
                "Draw",
                Quantity::power(power.draw).decimals(0),
            )),
            match power.limit {
                GpuPowerLimit::Enforced(limit) => Some(LabeledValue::new(
                    "Limit",
                    Quantity::power(limit).decimals(0),
                )),
                GpuPowerLimit::NotExposed => None,
            },
        ]
        .into_iter()
        .flatten(),
    ))
}

pub struct GpuPower {
    pub state: ChildState,
    pub sections: BTreeMap<GpuPowerSection, SectionNode<GpuPower>>,
}

fn power_draw_section(
    _node: &GpuPower,
    input: GpuInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input
        .device
        .snapshot_section(|gpu_snapshot| match gpu_snapshot.power_draw {
            GpuPowerReading::Drawing(draw) => gpu_power_section(&GpuPowerDraw {
                draw,
                limit: input.device.model.power_limit,
            }),
            GpuPowerReading::NotExposed => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the driver reports no power draw".into()),
            },
        })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuPowerSection {
    PowerDraw,
}

impl Default for GpuPower {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                GpuPowerSection::PowerDraw,
                SectionNode::<GpuPower>::listed(GpuSnapshotSource::NAME, power_draw_section),
            )]),
        }
    }
}

impl Display for GpuPower {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("GPU power")
    }
}

impl Index<GpuPowerSection> for GpuPower {
    type Output = SectionNode<GpuPower>;

    fn index(&self, section: GpuPowerSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GpuPower {
    type ChildKey = GpuPowerSection;
    type Child = SectionNode<GpuPower>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuPowerSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<GpuCard> for GpuPower {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: GpuInput<'_>, _clock: Clock) -> Presence {
        match input.device.power_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: GpuInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GpuIndicatorMessage> {
        IconGlyph::from(Phosphor::Lightning(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: GpuInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, GpuIndicatorMessage> {
        ControlledValue::Uncontrolled(input.device.snapshot_value().unlisted_while_missing().view(
            config,
            |_snapshot| match input.device.power_label() {
                Some(label) => panel_figures(&config.theme.font, watt_text(label.draw)).into(),
                None => Space::new().into(),
            },
        ))
    }
}
