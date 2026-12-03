use std::net::IpAddr;

use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::network_connectivity::{
    icmp_gateway_latency::GatewayLatencies,
    network_manager_proxies::{AddressAssignment, RouterGateway},
    sysfs_interface_faults::InterfaceFaultCounters,
};
use sottomano_toml_config::severity::Severity;
use uom::si::f64::InformationRate;

use crate::{
    group_indicators::group_indicator::GroupIndicator,
    panel_menus::network_menu::echo_probe_window_rows::probe_window_section,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFamily {
    Ipv4,
    Ipv6,
}

impl From<IpAddr> for AddressFamily {
    fn from(host: IpAddr) -> Self {
        match host {
            IpAddr::V4(_) => AddressFamily::Ipv4,
            IpAddr::V6(_) => AddressFamily::Ipv6,
        }
    }
}

impl AddressFamily {
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            AddressFamily::Ipv4 => "IPv4",
            AddressFamily::Ipv6 => "IPv6",
        }
    }
}

pub struct InterfaceAddressIndicator {
    pub family: AddressFamily,
}

impl InterfaceAddressIndicator {
    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        let glyph = match self.family {
            AddressFamily::Ipv4 => Phosphor::NumberCircleFour(Weight::Regular).into(),
            AddressFamily::Ipv6 => Phosphor::NumberCircleSix(Weight::Regular).into(),
        };
        GroupIndicator::glyph_only(
            self.family.title(),
            glyph,
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_hover_card(Box::new(|_| Vec::new()))
    }
}

pub struct InterfaceDnsIndicator;

impl InterfaceDnsIndicator {
    pub fn indicator<'indicator>() -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(
            "DNS",
            Phosphor::AddressBook(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_hover_card(Box::new(|_| Vec::new()))
    }
}

pub fn signal_level(quality: i64) -> Severity {
    match quality {
        ..10 => Severity::Critical,
        10..25 => Severity::Warning,
        _ => Severity::Normal,
    }
}

pub fn address_section(label: &str, assignment: &AddressAssignment) -> Section {
    let mask_label = if label == "IPv6" {
        "Prefix Length"
    } else {
        "Subnet Mask"
    };
    let AddressAssignment::Assigned(block) = assignment else {
        return Section::new(label, dictionary_table(Vec::new()));
    };
    let mut entries = vec![
        LabeledValue::new("Address", block.address.as_str()),
        LabeledValue::new(mask_label, block.mask.as_str()),
    ];
    if let RouterGateway::Routed(gateway) = &block.gateway {
        entries.push(LabeledValue::new("Gateway (Router)", gateway.as_str()));
    }
    Section::new(label, dictionary_table(entries))
}

pub fn family_address_sections(
    family: AddressFamily,
    ipv4_assignment: &AddressAssignment,
    ipv6_assignment: &AddressAssignment,
) -> Vec<Section> {
    let family_assignment = match family {
        AddressFamily::Ipv4 => ipv4_assignment,
        AddressFamily::Ipv6 => ipv6_assignment,
    };
    vec![address_section(family.title(), family_assignment)]
}

pub fn dns_section(servers: &[String]) -> Section {
    Section::new(
        "DNS",
        dictionary_table(
            servers
                .iter()
                .map(|server| LabeledValue::new("Server", server.as_str())),
        ),
    )
}

pub fn dns_server_sections(servers: &[String]) -> Vec<Section> {
    vec![dns_section(servers)]
}

pub fn link_stats_section(
    title: &str,
    rate_label: &str,
    rate: InformationRate,
    mtu: u32,
    fault_counters: InterfaceFaultCounters,
) -> Section {
    let rate_entry = (rate > InformationRate::default())
        .then(|| LabeledValue::new(rate_label, Quantity::link_rate(rate)));
    let mtu_entry =
        (mtu > 0).then(|| LabeledValue::new("Max Packet Size (MTU)", Quantity::count(mtu)));
    let fault_entries = [
        (
            "Receive Errors",
            fault_counters.receive_errors,
            Severity::Warning,
        ),
        (
            "Transmit Errors",
            fault_counters.transmit_errors,
            Severity::Warning,
        ),
        (
            "Received Packets Dropped",
            fault_counters.receive_dropped,
            Severity::Normal,
        ),
        (
            "Sent Packets Dropped",
            fault_counters.transmit_dropped,
            Severity::Normal,
        ),
    ]
    .into_iter()
    .filter(|(_, fault_count, _)| *fault_count > 0)
    .map(|(fault_label, fault_count, fault_level)| {
        LabeledValue::new(fault_label, Quantity::count(fault_count)).level(fault_level)
    });
    Section::new(
        title,
        dictionary_table(rate_entry.into_iter().chain(mtu_entry).chain(fault_entries)),
    )
}

pub fn family_router_sections(
    latencies: &GatewayLatencies,
    interface_name: &str,
    family: AddressFamily,
) -> Vec<Section> {
    latencies
        .gateways
        .iter()
        .filter(|gateway_latency| {
            gateway_latency.interface == interface_name
                && family == AddressFamily::from(gateway_latency.window.host)
        })
        .map(|gateway_latency| {
            probe_window_section(
                SectionTitle::captioned(
                    "Router",
                    "Echo round trips every five seconds to each router this link sends traffic \
                     through. Slow or lost replies here point at the local network rather than \
                     the provider.",
                ),
                &gateway_latency.window,
            )
        })
        .collect()
}
