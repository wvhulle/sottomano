use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTable, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    battery_power_profiles::upower_battery_state::{Battery, ChargeStatus, ChargerSupply},
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Power, power::watt};

use super::{PowerGroup, battery_refresh};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Refresh, SharedSource},
    },
    panel_menus::{
        hardware_menu::power_group::{
            PowerInteraction, PowerMessage, charger_connection::ChargerConnection,
        },
        menu_routing::PanelMenusMessage,
    },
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
    pub fn hover_card(&self) -> Vec<Section> {
        if self.connection().feeds_from_charger() {
            self.breakdown_on_ac()
        } else {
            self.breakdown_on_battery()
        }
    }
}

impl PowerGroup {
    pub(super) fn draw(&self) -> Option<PowerDraw> {
        self.battery
            .get()
            .map(|battery| PowerDraw::battery_draw(battery, self.power_profile.expected_draw()))
    }
}

pub struct PowerFlow<'model> {
    pub power: &'model PowerGroup,
}

impl<'model> PanelNode<'model> for PowerFlow<'model> {
    type Message = PowerMessage;
    type Interaction = PowerInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(POWER_FLOW_INDICATOR_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.power.draw() {
            Some(draw) if draw.connection().feeds_from_charger() => {
                Phosphor::PlugCharging(Weight::Regular).into()
            }
            Some(_) | None => Phosphor::Lightning(Weight::Regular).into(),
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let power = self.power;
        let Some(draw) = power.draw() else {
            return Vec::new();
        };
        let charger_sections = if draw.connection().feeds_from_charger() {
            power.charger.sections_described_by(charger_supply_sections)
        } else {
            Vec::new()
        };
        charger_sections
            .into_iter()
            .chain(power.battery.hover_card_with(draw.hover_card()))
            .map(ErasedNode::from)
            .chain([SharedSource::listed(ChargerSupply::NAME, || {
                snapshot_subscription::<ChargerSupply>(())
                    .map(PowerMessage::ChargerFetched)
                    .map(PanelMenusMessage::from)
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for PowerFlow<'model> {
    type Reading = Battery;

    fn reading(&self) -> Held<'model, Battery> {
        Held::from(&self.power.battery).unlisted_while_absent()
    }

    fn readout(
        &self,
        _battery: &'model Battery,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.power.draw() {
                Some(draw) => ReadoutLabel::Labeled(draw.flow_label(config.calendar.locale)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _battery: &'model Battery,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            POWER_FLOW_INDICATOR_NAME,
            match self.power.draw() {
                Some(draw) => draw.connection().status_look(draw.unplugged_state()),
                None => StatusLook::default(),
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<PowerMessage, PowerInteraction> {
        Refresh::Interaction(battery_refresh())
    }
}
