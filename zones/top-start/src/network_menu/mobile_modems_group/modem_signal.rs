use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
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

use super::mobile_modem::MobileModemRowFromParent;
use crate::network_menu::{
    discovery_freshness::DiscoveryFreshness, interface_address_sections::signal_level,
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
        row_input: MobileModemRowFromParent<'_>,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            Phosphor::Broadcast(Weight::Regular).into(),
            signal_status_look(row_input.modem),
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        config: &'node Config,
        row_input: MobileModemRowFromParent<'node>,
    ) -> Element<'node, NodeStateMessage> {
        DiscoveryFreshness::from(row_input.discovery)
            .value(row_input.modem)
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
    type FromParent<'parent> = MobileModemRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, from_parent))
                    .value(Self::value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(Self::icon_view(config, from_parent))
                .value(Self::value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent),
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

impl CardedNode for ModemSignal {
    fn name(&self) -> NodeName {
        NodeName::fixed(MODEM_SIGNAL_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let row_input = from_parent;
        let sections = {
            let modem = row_input.modem;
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
                sections.push(row_input.discovery.titled_section("Network", |_| {
                    SectionBody::from(dictionary_table(network_rows))
                }));
            }
            sections.extend(
                HardwareIdentity::from(modem)
                    .into_iter()
                    .map(|identity_body| {
                        row_input
                            .discovery
                            .titled_section("Hardware", |_| identity_body)
                    }),
            );
            sections
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
