use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, TimeDelta, Utc};
use sottomano_system_readings::network_connectivity::bluez_bluetooth::Bluetooth;

pub const RECONNECT_HORIZON: TimeDelta = TimeDelta::minutes(10);

#[derive(Debug, Default)]
pub struct ReconnectHistory {
    ever_connected: BTreeSet<String>,
    connected_now: BTreeSet<String>,
    reconnected_at: BTreeMap<String, Vec<DateTime<Utc>>>,
}

impl ReconnectHistory {
    pub fn observe(&mut self, bluetooth: &Bluetooth, now: DateTime<Utc>) {
        let connected_addresses: BTreeSet<String> = bluetooth
            .connected_devices()
            .map(|device| device.address.to_lowercase())
            .collect();
        let returned_addresses: Vec<String> = connected_addresses
            .difference(&self.connected_now)
            .filter(|address| self.ever_connected.contains(*address))
            .cloned()
            .collect();
        returned_addresses
            .into_iter()
            .for_each(|address| self.reconnected_at.entry(address).or_default().push(now));
        self.reconnected_at.values_mut().for_each(|moments| {
            moments.retain(|moment| now - *moment <= RECONNECT_HORIZON);
        });
        self.reconnected_at.retain(|_, moments| !moments.is_empty());
        self.ever_connected
            .extend(connected_addresses.iter().cloned());
        self.connected_now = connected_addresses;
    }

    #[must_use]
    pub fn recent_reconnects(&self, address: &str, now: DateTime<Utc>) -> usize {
        self.reconnected_at
            .get(&address.to_lowercase())
            .map_or(0, |moments| {
                moments
                    .iter()
                    .filter(|moment| now - **moment <= RECONNECT_HORIZON)
                    .count()
            })
    }
}
