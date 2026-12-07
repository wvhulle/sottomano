use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::hover_cards::hardware_identity_sections::HardwareIdentity;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{
        Mobile, MobileOperator, NetworkRegistration, SignalFreshness, SignalQuality,
    },
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::mobile_modem::MobileModemReadings;
use crate::{
    group_indicators::{
        gauge::{Gauge, percent_fill},
        node_tree::{
            HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage,
            PanelItem, PanelNode, PlacedReading,
        },
    },
    top_start_zone::network_menu::interface_address_sections::signal_level,
};

pub(super) const MODEM_SIGNAL_NAME: &str = "Signal";

fn signal_status_look(modem: &Mobile) -> StatusLook {
    let signal_severity = match modem.signal {
        SignalQuality::Measured { percent, .. } => signal_level(percent),
        SignalQuality::Unmeasured => Severity::Normal,
    };
    match modem.link_state() {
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
    }
}

pub struct ModemSignal {
    pub state: IndicatorState,
}

impl ModemSignal {
    pub fn icon_view<'node>(
        config: &Config,
        readings: &MobileModemReadings,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            Phosphor::Broadcast(Weight::Regular).into(),
            signal_status_look(&readings.modem),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        config: &'node Config,
        readings: &'node MobileModemReadings,
    ) -> Element<'node, NodeStateMessage> {
        readings
            .freshness
            .value(&readings.modem)
            .view(config, |modem| match modem.signal {
                SignalQuality::Measured { percent, .. } => Gauge::new(
                    percent_fill(percent),
                    signal_status_look(modem),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )
                .into(),
                SignalQuality::Unmeasured => Space::new().into(),
            })
    }
}

impl PanelNode for ModemSignal {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, MobileModemReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, MobileModemReadings>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, input.reading))
                    .value(Self::value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(Self::icon_view(config, input.reading))
                .value(Self::value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for ModemSignal {
    type CardInput<'input> = PlacedReading<'input, MobileModemReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(MODEM_SIGNAL_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            let modem = &readings.modem;
            let carrier = match &modem.operator {
                MobileOperator::Named(operator) => {
                    vec![LabeledValue::new("Carrier", operator.as_str())]
                }
                MobileOperator::Unannounced => Vec::new(),
            };
            let technology = (!modem.technology.is_empty())
                .then(|| LabeledValue::new("Network Type", modem.technology.join(", ")));
            let signal_strength = match modem.signal {
                SignalQuality::Measured { percent, freshness } => {
                    let signal_suffix = match freshness {
                        SignalFreshness::Recent => "",
                        SignalFreshness::Cached => " (cached)",
                    };
                    vec![LabeledValue::new(
                        "Signal Strength",
                        format!("{percent}%{signal_suffix}"),
                    )]
                }
                SignalQuality::Unmeasured => Vec::new(),
            };
            let registration = (modem.registration != NetworkRegistration::Unreported)
                .then(|| LabeledValue::new("Network Registration", modem.registration.label()));
            let network_rows: Vec<LabeledValue> = carrier
                .into_iter()
                .chain(technology)
                .chain(signal_strength)
                .chain(registration)
                .collect();
            let mut sections = Vec::new();
            if !network_rows.is_empty() {
                sections.push(Section::new("Network", dictionary_table(network_rows)));
            }
            sections.extend(HardwareIdentity::from(modem));
            sections
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
