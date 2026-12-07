use sottomano_toml_config::panel_menus::gaming_menu::gamepad_bindings::GamepadBindingsConfig;

use super::*;

fn machine_with(gate: PointerGate) -> GamepadMachine {
    GamepadMachine::new(GamepadStreamSettings {
        steering: GamepadBindingsConfig::default().pointer_steering(),
        gate,
        alias_bus: BluetoothAliasBus::Disconnected,
    })
}

fn right_stick_right(slot: usize) -> MachineInput {
    MachineInput::Raw(RawGamepadEvent::Stick {
        slot,
        stick: GamepadStick::Right,
        axis: PlaneAxis::Horizontal,
        deflection: 1.0,
    })
}

#[test]
fn only_the_driving_controller_steers_the_pointer() {
    let start = Instant::now();
    let mut machine = machine_with(PointerGate::driving_slots([32]));
    machine.step(right_stick_right(31), start);
    assert_eq!(machine.next_deadline(), None);
    machine.step(right_stick_right(32), start);
    assert!(machine.next_deadline().is_some());
}
