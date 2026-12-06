use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{
        Mobile, MobileModems, MobileOperator, NetworkRegistration, SignalFreshness, SignalQuality,
    },
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{MobileModemsGroup, MobileModemsInteraction, MobileModemsMessage};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::network_menu::interface_address_sections::signal_level,
};
pub struct ModemSignalIndicator<'view> {
    pub modem: &'view Mobile,
}

impl ModemSignalIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let mut network_entries = Vec::new();
        if let MobileOperator::Named(operator) = &self.modem.operator {
            network_entries.push(LabeledValue::new("Carrier", operator.as_str()));
        }
        if !self.modem.technology.is_empty() {
            network_entries.push(LabeledValue::new(
                "Network Type",
                self.modem.technology.join(", "),
            ));
        }
        if let SignalQuality::Measured { percent, freshness } = self.modem.signal {
            let signal_suffix = match freshness {
                SignalFreshness::Recent => "",
                SignalFreshness::Cached => " (cached)",
            };
            network_entries.push(LabeledValue::new(
                "Signal Strength",
                format!("{percent}%{signal_suffix}"),
            ));
        }
        if self.modem.registration != NetworkRegistration::Unreported {
            network_entries.push(LabeledValue::new(
                "Network Registration",
                self.modem.registration.label(),
            ));
        }
        vec![
            Section::new("Network", dictionary_table(network_entries)),
            Section::from(self.modem),
        ]
    }
}

pub struct ModemSignal<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
    pub modem: &'model Mobile,
}

impl<'model> PanelNode<'model> for ModemSignal<'model> {
    type Message = MobileModemsMessage;
    type Interaction = MobileModemsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Signal")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Broadcast(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.mobile_modems
            .mobile_modems
            .hover_card_with(ModemSignalIndicator { modem: self.modem }.hover_card())
    }
}

impl<'model> Indicator<'model> for ModemSignal<'model> {
    type Reading = MobileModems;

    fn reading(&self) -> Held<'model, MobileModems> {
        Held::from(&self.mobile_modems.mobile_modems)
    }

    fn readout(
        &self,
        _modems: &'model MobileModems,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match self.modem.signal {
            SignalQuality::Measured { percent, .. } => {
                let fill = percent_fill(percent);
                IndicatorReadout {
                    gauge: ReadoutGauge::Gauged { fill, live: fill },
                    ..IndicatorReadout::default()
                }
            }
            SignalQuality::Unmeasured => IndicatorReadout::default(),
        }
    }

    fn alert(
        &self,
        _modems: &'model MobileModems,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        let signal_severity = match self.modem.signal {
            SignalQuality::Measured { percent, .. } => signal_level(percent),
            SignalQuality::Unmeasured => Severity::Normal,
        };
        IndicatorAlert::new(
            "Signal",
            match self.modem.link_state() {
                LinkPhase::Switching => StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                LinkPhase::Up => StatusLook {
                    severity: signal_severity,
                    ..StatusLook::default()
                },
                LinkPhase::Down => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            },
        )
    }
}
