use sottomano_bottom_end_zone::session_menu::SessionParentState;
use sottomano_bottom_start_zone::{
    BottomStartParentState, applications_menu::ApplicationsFromParent,
    settings_menu::SettingsParentState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::gamepad_steer_properties::ConnectedControllersSource;
use sottomano_top_center_zone::agenda_menu::AgendaParentState;
use sottomano_top_end_zone::TopEndParentState;

use crate::panel_menus::{ShellReadings, shared_menu_state::SharedMenuState};

#[derive(Clone, Copy)]
pub struct BarInput<'root> {
    pub shared_state: &'root SharedMenuState,
    pub shell_readings: ShellReadings<'root>,
    pub clock: Clock,
}

impl<'parent> From<BarInput<'parent>> for &'parent LatestSourceValue<ConnectedControllersSource> {
    fn from(parent: BarInput<'parent>) -> Self {
        &parent
            .shared_state
            .gaming_readings
            .gamepad_state
            .controllers
    }
}

impl<'parent> From<BarInput<'parent>> for AgendaParentState<'parent> {
    fn from(parent: BarInput<'parent>) -> Self {
        AgendaParentState {
            quiet_schedule: &parent.shared_state.quiet_schedule,
            session_focus: &parent.shared_state.session_focus,
            location: &parent.shared_state.location,
            notification_status: parent.shell_readings.notification_status,
            clock: parent.clock,
        }
    }
}

impl<'parent> From<BarInput<'parent>> for TopEndParentState<'parent> {
    fn from(parent: BarInput<'parent>) -> Self {
        TopEndParentState {
            gaming_readings: &parent.shared_state.gaming_readings,
            audio_session: &parent.shared_state.audio_session,
            camera_holders: &parent.shared_state.camera_holders,
            dark_mode: &parent.shared_state.dark_mode.readings,
            idle_chain: parent.shared_state.idle_control.chain_state.idle_chain(),
            desktop_entries: parent.shell_readings.desktop_entries,
            outputs: parent.shell_readings.outputs,
            icon_catalog: parent.shell_readings.icon_catalog,
        }
    }
}

impl<'parent> From<BarInput<'parent>> for BottomStartParentState<'parent> {
    fn from(parent: BarInput<'parent>) -> Self {
        let launcher_options = parent.shared_state.shell_settings.launcher;
        BottomStartParentState {
            applications: ApplicationsFromParent {
                app_launches: &parent.shared_state.app_launches,
                open_app_listing: launcher_options.open_app_listing,
                category_app_order: launcher_options.category_app_order,
                icon_catalog: parent.shell_readings.icon_catalog,
                output: parent.shell_readings.menu_output,
            },
            settings: SettingsParentState {
                shell_settings: &parent.shared_state.shell_settings,
                scheme: parent.shared_state.dark_mode.scheme(),
                workspace_switcher: parent.shell_readings.workspace_switcher,
                window_list: parent.shell_readings.window_list,
                toast_arrangement: parent.shell_readings.toast_arrangement,
                menu_behaviour: parent.shell_readings.menu_behaviour,
                menu_bar: parent.shared_state.window_menu_bar.switch_input(),
            },
        }
    }
}

impl<'parent> From<BarInput<'parent>> for SessionParentState<'parent> {
    fn from(parent: BarInput<'parent>) -> Self {
        SessionParentState {
            chain_state: &parent.shared_state.idle_control.chain_state,
            tray: &parent.shared_state.tray,
            icon_catalog: parent.shell_readings.icon_catalog,
            window_placement: parent.shell_readings.window_placement,
        }
    }
}
