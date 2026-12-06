use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{
        Mobile, MobileOperator, NetworkRegistration, SignalFreshness, SignalQuality,
    },
    network_manager_proxies::LinkPhase,
};
use sottomano_toml_config::severity::Severity;

use super::{MobileModemNode, MobileModemsGroup};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        menu_routing::PanelMenusMessage, network_menu::interface_address_sections::signal_level,
    },
};
pub struct ModemSignalIndicator<'view> {
    pub modem: &'view Mobile,
}

impl<'view> ModemSignalIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        let (signal_severity, gauge) = match self.modem.signal {
            SignalQuality::Measured { percent, .. } => {
                let fill = percent_fill(percent);
                (
                    signal_level(percent),
                    ReadoutGauge::Gauged { fill, live: fill },
                )
            }
            SignalQuality::Unmeasured => (Severity::Normal, ReadoutGauge::Ungauged),
        };
        let state = match self.modem.link_state() {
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
        };
        GroupIndicator::glyph_only("Signal", Phosphor::Broadcast(Weight::Regular).into())
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Unlabeled,
                gauge,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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

impl MobileModemsGroup {
    pub(super) fn modem_signal_row<'view>(
        &'view self,
        modem: &'view Mobile,
    ) -> GroupIndicator<'view> {
        ModemSignalIndicator { modem }
            .indicator()
            .with_hover_card(Box::new(move |_| {
                self.mobile_modems
                    .hover_card_with(ModemSignalIndicator { modem }.hover_card())
            }))
    }
}

pub struct ModemSignalRow<'model> {
    pub group: MobileModemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ModemSignalRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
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
