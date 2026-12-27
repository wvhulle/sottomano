use iced::{
    Element,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::DrawPlacement;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::gamepad_steer_properties::ConnectedControllersSource;
use sottomano_toml_config::Config;

use super::{BluetoothAdapters, BluetoothAdaptersMessage};

impl BluetoothAdapters {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
    ) -> Element<'node, BluetoothAdaptersMessage> {
        let adapter_input = self.adapter_input(connected_controllers);
        let instance_views = self.adapters.iter().map(|(controller_name, adapter)| {
            adapter
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
                        DrawPlacement::GroupRow(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    adapter_input,
                )
                .map(move |message| {
                    BluetoothAdaptersMessage::Instance(controller_name.clone(), message)
                })
        });
        match placement {
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }
}
