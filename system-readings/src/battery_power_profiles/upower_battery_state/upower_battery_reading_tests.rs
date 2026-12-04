use super::*;

fn plugged_in(status: ChargeStatus, capacity_percent: u8, limit: f64) -> Battery {
    Battery {
        status,
        capacity: Ratio::new::<percent>(f64::from(capacity_percent)),
        energy: Energy::new::<microwatt_hour>(0.0),
        energy_full: Energy::new::<microwatt_hour>(50e6),
        power: Power::new::<watt>(0.0),
        charge_limit: Ratio::new::<ratio>(limit),
        charge_behaviour: ChargeBehaviour::Auto,
        serial: String::new(),
        identity: DeviceIdentity::default(),
        technology: HardwareText::Unreported,
    }
}

#[test]
fn not_charging_at_the_limit_is_held_there() {
    let battery = plugged_in(ChargeStatus::NotCharging, 80, 0.8);
    assert_eq!(battery.idle_reason(), Some(IdleReason::AtLimit));
}
