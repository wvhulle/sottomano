use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum BluetoothAdapterIndicatorKey {
    AdapterRadio,
    AdapterPower,
    ConnectedPeripheral { address: String, name: String },
}

impl Display for BluetoothAdapterIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            BluetoothAdapterIndicatorKey::AdapterRadio => formatter.write_str("Bluetooth adapter"),
            BluetoothAdapterIndicatorKey::AdapterPower => formatter.write_str("Bluetooth power"),
            BluetoothAdapterIndicatorKey::ConnectedPeripheral { address, name } => {
                write!(formatter, "{name} {address}")
            }
        }
    }
}
