use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    battery_power_profiles::upower_battery_state::{Battery, BatterySource, ChargeStatus},
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Crossing, SeverityLimits},
};

use super::{PowerGroup, PowerIndicatorMessage, PowerInput, charger_connection::ChargerConnection};

pub(super) const BATTERY_CHARGE_GLYPH: Phosphor = Phosphor::BatteryFull(Weight::Regular);

pub fn battery_section(battery: &Battery) -> SectionBody {
    SectionBody::from(dictionary_table(
        [
            Some(LabeledValue::new(
                "Level",
                Quantity::share(battery.capacity),
            )),
            (battery.status != ChargeStatus::Unreported)
                .then(|| LabeledValue::new("Status", battery.status.as_str())),
            Some(LabeledValue::new(
                "Remaining",
                Quantity::energy(battery.energy),
            )),
        ]
        .into_iter()
        .flatten(),
    ))
}

pub(super) fn battery_look(battery: &Battery, charge: SeverityLimits<Percentage>) -> StatusLook {
    ChargerConnection::from(battery).status_look(StatusLook {
        severity: Crossing::Below.severity(&battery.capacity, &charge.converted()),
        ..StatusLook::default()
    })
}

pub struct BatteryCharge {
    pub state: ChildState,
    pub sections: BTreeMap<BatteryChargeSection, SectionNode<BatteryCharge>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BatteryChargeSection {
    Level,
    Hardware,
}

impl Default for BatteryCharge {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    BatteryChargeSection::Level,
                    SectionNode::<BatteryCharge>::listed(BatterySource::NAME, level_section),
                ),
                (
                    BatteryChargeSection::Hardware,
                    SectionNode::<BatteryCharge> {
                        title: "Hardware",
                        presence: hardware_presence,
                        draw: hardware_section,
                    },
                ),
            ]),
        }
    }
}

fn level_section(
    _node: &BatteryCharge,
    input: PowerInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input.readings.battery.section(battery_section)
}

fn hardware_presence(_node: &BatteryCharge, input: PowerInput<'_>) -> Presence {
    match input.readings.battery.get().map(HardwareIdentity::from) {
        Some(identity) if !identity.identity_rows.is_empty() => Presence::Listed,
        Some(_) | None => Presence::Unlisted,
    }
}

fn hardware_section(
    _node: &BatteryCharge,
    input: PowerInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input.readings.battery.section(|battery| {
        SectionBody::from(dictionary_table(
            HardwareIdentity::from(battery).identity_rows,
        ))
    })
}

impl Display for BatteryCharge {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Charge")
    }
}

impl Index<BatteryChargeSection> for BatteryCharge {
    type Output = SectionNode<BatteryCharge>;

    fn index(&self, section: BatteryChargeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BatteryCharge {
    type ChildKey = BatteryChargeSection;
    type Child = SectionNode<BatteryCharge>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PowerInput<'parent>;
    type Message = PowerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = BatteryChargeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PowerGroup> for BatteryCharge {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PowerIndicatorMessage> {
        let (glyph, look) = match input.readings.battery.get() {
            Some(battery) => (
                ChargerConnection::from(battery).battery_glyph(battery.capacity),
                battery_look(battery, config.panel_menus.hardware.power.charge),
            ),
            None => (IconGlyph::from(BATTERY_CHARGE_GLYPH), StatusLook::default()),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        glyph.view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: PowerInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, PowerIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.battery).view(
            config,
            |battery| {
                Gauge::new(
                    battery.capacity,
                    self.state.indicator().recovery.shown_look(
                        battery_look(battery, config.panel_menus.hardware.power.charge),
                        clock,
                    ),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into()
            },
        ))
    }

    fn reading_changed(
        &mut self,
        input: PowerInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<PowerIndicatorMessage>> {
        match input.readings.battery.get() {
            Some(battery) => {
                let look = battery_look(battery, config.panel_menus.hardware.power.charge);
                self.state
                    .indicator_mut()
                    .observed(look.severity, config, clock)
            }
            None => NodeAction::None,
        }
    }
}
