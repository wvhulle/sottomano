use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::battery_power_profiles::upower_battery_state::{
    Battery, ChargeStatus,
};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Ratio, ratio::percent};

use super::{PowerGroup, PowerGroupNode, battery_refresh};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::hardware_menu::power_group::charger_connection::ChargerConnection,
};

pub const CHARGE_INDICATOR_NAME: &str = "Charge";

pub(super) const BATTERY_CHARGE_GLYPH: Phosphor = Phosphor::BatteryFull(Weight::Regular);

fn capacity_state(capacity: Ratio) -> StatusLook {
    if capacity <= Ratio::new::<percent>(15.0) {
        StatusLook {
            severity: Severity::Critical,
            ..StatusLook::default()
        }
    } else if capacity <= Ratio::new::<percent>(30.0) {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    } else {
        StatusLook::default()
    }
}

pub fn battery_indicator(battery: &Battery) -> GroupIndicator<'_> {
    let connection = ChargerConnection::from(battery);
    GroupIndicator::glyph_only(
        CHARGE_INDICATOR_NAME,
        connection.battery_glyph(battery.capacity),
    )
    .with_status_look(connection.status_look(capacity_state(battery.capacity)))
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Unlabeled,
        gauge: ReadoutGauge::Gauged {
            fill: battery.capacity,
            live: battery.capacity,
        },
        badge: ReadoutBadge::Unbadged,
    })
    .with_hover_card(Box::new(move |_| battery_hover_card(battery)))
}

pub fn battery_hover_card(battery: &Battery) -> Vec<Section> {
    vec![Section::new(
        "Battery level",
        dictionary_table(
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
        ),
    )]
}

impl PowerGroup {
    pub(super) fn battery_charge_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.battery.indicator_rows(
            |held_snapshot| {
                self.battery_charge_indicator(battery_indicator(held_snapshot))
                    .when_shown()
            },
            BATTERY_CHARGE_GLYPH.into(),
        )
    }

    fn battery_charge_indicator<'view>(
        &'view self,
        charge_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        charge_indicator
            .with_hover_card(Box::new(move |_| {
                let mut sections = self.battery.sections_described_by(battery_hover_card);
                sections.extend(
                    self.battery
                        .sections_described_by(|battery| vec![Section::from(battery)]),
                );
                sections
            }))
            .refreshed_by(battery_refresh())
    }
}

pub struct BatteryChargeRow<'model> {
    pub group: PowerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for BatteryChargeRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
