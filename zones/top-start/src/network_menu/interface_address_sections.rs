use std::net::IpAddr;

use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::{
    icmp_gateway_latency::{GatewayLatencies, GatewayLatenciesSource, RoutedGatewaysSource},
    network_manager_proxies::{AddressAssignment, AddressBlock, RouterGateway},
    sysfs_interface_faults::InterfaceFaultCounters,
};
use sottomano_toml_config::{
    configured_quantities::ConfiguredDuration,
    severity::{Severity, SeverityLimits},
};
use uom::si::f64::InformationRate;

use crate::network_menu::echo_probe_window_rows::probe_window_section;

#[derive(Clone, Copy)]
pub struct GatewayReadings<'parent> {
    pub routed_gateways: &'parent LatestSourceValue<RoutedGatewaysSource>,
    pub gateway_latencies: &'parent LatestSourceValue<GatewayLatenciesSource>,
}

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
    #[must_use]
    pub fn glyph(&self) -> Phosphor {
        match self.family {
            AddressFamily::Ipv4 => Phosphor::NumberCircleFour(Weight::Regular),
            AddressFamily::Ipv6 => Phosphor::NumberCircleSix(Weight::Regular),
        }
    }
}

pub struct InterfaceDnsIndicator;

impl InterfaceDnsIndicator {
    pub const NAME: &str = "DNS";
    pub fn discovered_glyph() -> IconGlyph {
        Phosphor::AddressBook(Weight::Regular).into()
    }
}

pub fn signal_level(quality: i64) -> Severity {
    match quality {
        ..10 => Severity::Critical,
        10..25 => Severity::Warning,
        _ => Severity::Normal,
    }
}

pub fn address_section(label: &str, block: &AddressBlock) -> SectionBody {
    let mask_label = if label == "IPv6" {
        "Prefix Length"
    } else {
        "Subnet Mask"
    };
    let mut entries = vec![
        LabeledValue::new("Address", block.address.as_str()),
        LabeledValue::new(mask_label, block.mask.as_str()),
    ];
    if let RouterGateway::Routed(gateway) = &block.gateway {
        entries.push(LabeledValue::new("Gateway (Router)", gateway.as_str()));
    }
    SectionBody::from(dictionary_table(entries))
}

pub fn family_address_section(
    family: AddressFamily,
    ipv4_assignment: &AddressAssignment,
    ipv6_assignment: &AddressAssignment,
) -> SectionBody {
    let family_assignment = match family {
        AddressFamily::Ipv4 => ipv4_assignment,
        AddressFamily::Ipv6 => ipv6_assignment,
    };
    match family_assignment {
        AddressAssignment::Assigned(block) => address_section(family.title(), block),
        AddressAssignment::Unassigned => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(format!("no {} address", family.title())),
        },
    }
}

pub fn dns_section(servers: &[String]) -> SectionBody {
    SectionBody::from(dictionary_table(
        servers
            .iter()
            .map(|server| LabeledValue::new("Server", server.as_str())),
    ))
}

pub fn dns_server_section(servers: &[String]) -> SectionBody {
    if servers.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no DNS servers".into()),
        };
    }
    dns_section(servers)
}

pub fn link_stats_rows(
    rate_label: &str,
    rate: InformationRate,
    mtu: u32,
    fault_counters: InterfaceFaultCounters,
) -> Vec<LabeledValue> {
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
    rate_entry
        .into_iter()
        .chain(mtu_entry)
        .chain(fault_entries)
        .collect()
}

pub fn family_router_section(
    latencies: &GatewayLatencies,
    interface_name: &str,
    family: AddressFamily,
    latency: SeverityLimits<ConfiguredDuration>,
) -> SectionBody {
    match latencies.gateways.iter().find(|gateway_latency| {
        gateway_latency.interface == interface_name
            && family == AddressFamily::from(gateway_latency.window.host)
    }) {
        Some(gateway_latency) => SectionBody {
            caption: Caption::Captioned(
                "Echo round trips every five seconds to the router this link sends traffic \
                 through. Slow or lost replies here point at the local network rather than the \
                 provider."
                    .into(),
            ),
            ..probe_window_section(&gateway_latency.window, latency)
        },
        None => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no router on this link answers probes".into()),
        },
    }
}
