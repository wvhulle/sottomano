use udev::Device;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InterfaceFaultCounters {
    pub receive_errors: u64,
    pub transmit_errors: u64,
    pub receive_dropped: u64,
    pub transmit_dropped: u64,
}

impl From<&str> for InterfaceFaultCounters {
    fn from(interface: &str) -> Self {
        let net_device = Device::from_subsystem_sysname("net".to_owned(), interface.to_owned())
            .inspect_err(|lookup_failure| {
                tracing::debug!(%interface, error = %lookup_failure, "interface faults: interface not found");
            })
            .ok();
        let counter_named = |counter_file: &str| {
            net_device
                .as_ref()
                .and_then(|device| device.attribute_value(format!("statistics/{counter_file}")))
                .and_then(|value| value.to_str())
                .and_then(|counter_text| {
                    counter_text
                        .trim()
                        .parse()
                        .inspect_err(|parse_failure| {
                            tracing::debug!(%interface, %counter_file, error = %parse_failure, "interface faults: invalid counter");
                        })
                        .ok()
                })
                .unwrap_or_default()
        };
        Self {
            receive_errors: counter_named("rx_errors"),
            transmit_errors: counter_named("tx_errors"),
            receive_dropped: counter_named("rx_dropped"),
            transmit_dropped: counter_named("tx_dropped"),
        }
    }
}
