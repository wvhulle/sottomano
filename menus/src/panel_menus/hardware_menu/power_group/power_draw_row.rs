use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionTable, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    battery_power_profiles::upower_battery_state::{Battery, ChargeStatus, ChargerSupply},
};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Power, power::watt};

use super::{PowerGroup, PowerGroupNode, battery_refresh};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    panel_menus::hardware_menu::power_group::charger_connection::ChargerConnection,
};

const POWER_WARN_W: f64 = 10.0;
const POWER_CRITICAL_W: f64 = 20.0;

pub const POWER_FLOW_INDICATOR_NAME: &str = "Power flow";

#[derive(Debug, Clone, Copy)]
pub enum LaptopDrawEstimate {
    NotModelled,
    Modelled(Power),
}

pub struct PowerDraw {
    power: Power,
    status: ChargeStatus,
    expected_laptop: LaptopDrawEstimate,
}

impl PowerDraw {
    pub fn battery_draw(battery: &Battery, expected_laptop: LaptopDrawEstimate) -> Self {
        PowerDraw {
            power: battery.power,
            status: battery.status,
            expected_laptop,
        }
    }

    pub fn connection(&self) -> ChargerConnection {
        ChargerConnection::from(self.status)
    }

    fn breakdown_on_battery(&self) -> Vec<Section> {
        vec![Section::new("On battery", self.battery_feeds_table())]
    }

    fn battery_feeds_table(&self) -> SectionTable {
        dictionary_table([LabeledValue::new("Laptop", Quantity::power(self.power))])
    }

    fn breakdown_on_ac(&self) -> Vec<Section> {
        vec![Section::new("Power split", self.charger_feeds_table())]
    }

    fn charger_feeds_table(&self) -> SectionTable {
        let into_battery = LabeledValue::new("Into battery", Quantity::power(self.power));
        match self.expected_laptop {
            LaptopDrawEstimate::Modelled(laptop) => dictionary_table([
                LabeledValue::new("Laptop (estimated)", Quantity::power(laptop)),
                into_battery,
            ]),
            LaptopDrawEstimate::NotModelled => dictionary_table([into_battery]),
        }
    }

    fn flow_label(&self, locale: Locale) -> String {
        match self.connection() {
            ChargerConnection::Charging => Quantity::signed_power(self.power),
            ChargerConnection::PluggedIdle
            | ChargerConnection::Unplugged
            | ChargerConnection::Unreported => Quantity::power(self.power),
        }
        .localized_text(locale)
    }

    fn unplugged_state(&self) -> StatusLook {
        if self.status != ChargeStatus::Discharging {
            StatusLook::default()
        } else if self.power > Power::new::<watt>(POWER_CRITICAL_W) {
            StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            }
        } else if self.power > Power::new::<watt>(POWER_WARN_W) {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
        }
    }
}

fn charger_rating_table(charger: &ChargerSupply) -> SectionTable {
    match charger {
        ChargerSupply::Online(limit) => dictionary_table([
            LabeledValue::new("Rated", Quantity::power(limit.power())),
            LabeledValue::new("Voltage", Quantity::voltage(limit.voltage)),
            LabeledValue::new("Current", Quantity::current(limit.current)),
        ]),
        ChargerSupply::NoChargerOnline => dictionary_table([]),
    }
}

pub fn charger_supply_sections(charger_supply: &ChargerSupply) -> Vec<Section> {
    match charger_supply {
        ChargerSupply::Online(_) => vec![Section::new(
            "Charger connected",
            charger_rating_table(charger_supply),
        )],
        ChargerSupply::NoChargerOnline => Vec::new(),
    }
}

impl PowerDraw {
    pub fn indicator<'indicator>(self, locale: Locale) -> GroupIndicator<'indicator> {
        let connection = self.connection();
        let glyph = if connection.feeds_from_charger() {
            Phosphor::PlugCharging(Weight::Regular).into()
        } else {
            Phosphor::Lightning(Weight::Regular).into()
        };
        let state = connection.status_look(self.unplugged_state());
        GroupIndicator::glyph_only(POWER_FLOW_INDICATOR_NAME, glyph)
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(self.flow_label(locale)),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        if self.connection().feeds_from_charger() {
            self.breakdown_on_ac()
        } else {
            self.breakdown_on_battery()
        }
    }
}

impl PowerGroup {
    pub(super) fn power_draw_rows(&self, locale: Locale) -> Vec<GroupIndicator<'_>> {
        self.draw()
            .map(|draw| self.power_draw_indicator(draw, locale))
            .into_iter()
            .collect()
    }

    pub(super) fn draw(&self) -> Option<PowerDraw> {
        self.battery
            .get()
            .map(|battery| PowerDraw::battery_draw(battery, self.power_profile.expected_draw()))
    }

    fn power_draw_indicator(&self, draw: PowerDraw, locale: Locale) -> GroupIndicator<'_> {
        draw.indicator(locale)
            .with_hover_card(Box::new(move |_| {
                self.draw().map_or_else(Vec::new, |current_draw| {
                    let mut sections = if current_draw.connection().feeds_from_charger() {
                        self.charger.sections_described_by(charger_supply_sections)
                    } else {
                        Vec::new()
                    };
                    sections.extend(self.battery.hover_card_with(current_draw.hover_card()));
                    sections
                })
            }))
            .refreshed_by(battery_refresh())
    }
}

pub struct PowerDrawRow<'model> {
    pub group: PowerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for PowerDrawRow<'model> {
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

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = self.group;
        vec![Box::new(SourceNode {
            key: NodeKey::Source {
                owner: Box::new(self.key()),
                source: ChargerSupply::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: move || super::charger_card_sources(group.config),
        }) as BoxedNode<'model>]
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
