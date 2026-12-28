use gamepad_steer_proxy::{compositor_custody::ControllerCustody, steer_bus::hand_over_controller};
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, NodeAction, settle_discovered_groups,
};
use sottomano_surfaces::{
    background_runtime::background_work::{logged_failure_task, source_subscription},
    menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address;
use sottomano_system_readings::gamepad_steer_properties::{
    CompositorControllersSource, ConnectedControllersSource, DeviceDiscoverySource,
    GamepadBindingsConfigSource, RadioSurroundingsSource,
};

use super::{ControllerGroup, ControllerIndicatorMessage, SteerPropertyReading};
use crate::gaming_menu::{GamingMenu, GamingReadings, menu_routing::GamingMenuMessage};

impl GamingMenu {
    pub(in crate::gaming_menu) fn settle_controllers(
        &mut self,
        readings: &GamingReadings,
    ) -> Vec<GamingGroupKey> {
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, GamingGroupKey::Controller(_)),
            readings
                .gamepad_state
                .controllers_in_player_order()
                .into_iter()
                .map(|controller| {
                    (
                        GamingGroupKey::Controller(controller.link.custody_key().to_owned()),
                        move || Box::new(ControllerGroup::from(controller)) as Box<_>,
                    )
                }),
        )
    }

    pub(in crate::gaming_menu) fn controller_pressed(
        &self,
        custody_key: String,
        press: ControllerIndicatorMessage,
        readings: &GamingReadings,
    ) -> NodeAction<GamingMenuMessage> {
        match press {
            ControllerIndicatorMessage::ToggleCompositorDriving => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let custody = match readings.gamepad_state.compositor_controllers.get() {
                    Some(driving) if driving.custody_keys.contains(&custody_key) => {
                        ControllerCustody::HandedOver
                    }
                    Some(_) | None => ControllerCustody::Compositor,
                };
                let session = session_bus.connection.clone();
                logged_failure_task("hand over gamepad".to_owned(), async move {
                    hand_over_controller(&session, &custody_key, custody).await
                })
                .into()
            }
            ControllerIndicatorMessage::DisconnectBluetooth => {
                let Some(hardware_address) = readings
                    .gamepad_state
                    .controllers
                    .get()
                    .and_then(|controllers| controllers.with_custody_key(&custody_key))
                    .and_then(|physical| physical.link.bluetooth_address())
                    .map(str::to_owned)
                else {
                    return NodeAction::None;
                };
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    "disconnect Bluetooth controller".to_owned(),
                    disconnect_bluetooth_address(system_bus.clone(), hardware_address),
                )
                .into()
            }
        }
    }

    pub(in crate::gaming_menu) fn gamepad_steer_feeds(&self) -> Subscription<GamingMenuMessage> {
        Subscription::batch([
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(ConnectedControllersSource { session_bus })
                })
                .map(|outcome| {
                    GamingMenuMessage::SteerProperty(SteerPropertyReading::Controllers(Box::new(
                        outcome,
                    )))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(GamepadBindingsConfigSource { session_bus })
                })
                .map(|outcome| {
                    GamingMenuMessage::SteerProperty(SteerPropertyReading::Bindings(Box::new(
                        outcome,
                    )))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(CompositorControllersSource { session_bus })
                })
                .map(|outcome| {
                    GamingMenuMessage::SteerProperty(SteerPropertyReading::CompositorControllers(
                        Box::new(outcome),
                    ))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(DeviceDiscoverySource { session_bus })
                })
                .map(|outcome| {
                    GamingMenuMessage::SteerProperty(SteerPropertyReading::Discovery(Box::new(
                        outcome,
                    )))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(RadioSurroundingsSource { session_bus })
                })
                .map(|outcome| {
                    GamingMenuMessage::SteerProperty(SteerPropertyReading::RadioSurroundings(
                        Box::new(outcome),
                    ))
                }),
        ])
    }
}
