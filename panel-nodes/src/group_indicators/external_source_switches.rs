use notulist_dictation_proxy::DictationPhase;
use sottomano_compositor_model::compositor_styling_model::{EdgeShadowVisibility, ShellBlurDepth};
use sottomano_surfaces::{
    notification_toasts::toast_preferences::{AlertSound, QuietPhase, ToastArrangement},
    window_list::{WindowRowLayout, WindowTitleLength},
    workspace_switcher::{
        empty_workspace_folding::EmptyWorkspaces, switcher_state::WorkspacesPlacement,
    },
};
use sottomano_system_commands::{
    cpu_memory_compute::amd_x3d_mode_writes::write_x3d_cache_preference,
    screen_brightness_color::{clight_calibration_writes, umbra_mode_writes},
};
use sottomano_system_readings::{
    cpu_memory_compute::amd_x3d_cache_preference::X3dCachePreference,
    media_playback_audio::pipewire_audio::MuteState,
    network_connectivity::bluez_bluetooth::AdapterPower,
    screen_brightness_color::{
        clight_auto_brightness::{AutoBrightness, BrightnessCalibration},
        solar_switch_schedule::ColorMode,
        umbra_dark_mode::DarkMode,
    },
    system_protocol_clients::{
        dbus_desktop_buses::{BusReadError, SessionBus, SystemBus},
        shell_command_output::WatchedCommandError,
        sysfs_attribute_reads::FileReadError,
    },
    voice_dictation_input::notulist_dbus_dictation::NotulistDictation,
};

use crate::group_indicators::{
    slider_control::SliderActivity,
    toggle_control::{SwitchPosition, ToggleableSource},
};

impl From<AlertSound> for SwitchPosition {
    fn from(alert_sound: AlertSound) -> Self {
        match alert_sound {
            AlertSound::Audible => SwitchPosition::On,
            AlertSound::Silent => SwitchPosition::Off,
        }
    }
}

impl From<QuietPhase> for SwitchPosition {
    fn from(quiet_phase: QuietPhase) -> Self {
        match quiet_phase {
            QuietPhase::Active => SwitchPosition::On,
            QuietPhase::Inactive => SwitchPosition::Off,
        }
    }
}

impl From<MuteState> for SliderActivity {
    fn from(mute_state: MuteState) -> Self {
        match mute_state {
            MuteState::Muted => SliderActivity::Inactive,
            MuteState::Audible => SliderActivity::Active,
        }
    }
}

impl From<&NotulistDictation> for SwitchPosition {
    fn from(dictation: &NotulistDictation) -> Self {
        match dictation.phase {
            DictationPhase::OpeningMicrophone
            | DictationPhase::Listening
            | DictationPhase::LoadingModel => SwitchPosition::On,
            DictationPhase::Idle
            | DictationPhase::Finishing
            | DictationPhase::StoppedByError(_) => SwitchPosition::Off,
        }
    }
}

impl ToggleableSource for DarkMode {
    type ToggleInputs = ();

    fn toggled_value(&self) -> Self {
        DarkMode {
            color_mode: self.color_mode.opposite_mode(),
        }
    }

    fn apply_toggle(
        &self,
        (): (),
    ) -> impl Future<Output = Result<(), WatchedCommandError>> + Send + 'static {
        async fn toggled_color_mode() -> Result<(), WatchedCommandError> {
            Ok(umbra_mode_writes::toggle_mode().await?)
        }

        toggled_color_mode()
    }

    fn switch_position(&self) -> SwitchPosition {
        match self.color_mode {
            ColorMode::Dark => SwitchPosition::On,
            ColorMode::Light => SwitchPosition::Off,
        }
    }

    fn press_action_text(&self) -> &'static str {
        match self.color_mode {
            ColorMode::Dark => "switch apps and the desktop to the light theme",
            ColorMode::Light => "switch apps and the desktop to the dark theme",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BrightnessCalibrationBuses {
    pub session_bus: SessionBus,
    pub system_bus: SystemBus,
}

impl ToggleableSource for AutoBrightness {
    type ToggleInputs = BrightnessCalibrationBuses;

    fn toggled_value(&self) -> Self {
        AutoBrightness {
            calibration: self.calibration.flipped(),
        }
    }

    fn apply_toggle(
        &self,
        BrightnessCalibrationBuses {
            session_bus,
            system_bus,
        }: BrightnessCalibrationBuses,
    ) -> impl Future<Output = Result<(), BusReadError>> + Send + 'static {
        clight_calibration_writes::flip(session_bus, system_bus)
    }

    fn switch_position(&self) -> SwitchPosition {
        match self.calibration {
            BrightnessCalibration::FromWebcam => SwitchPosition::On,
            BrightnessCalibration::Fixed => SwitchPosition::Off,
        }
    }

    fn press_action_text(&self) -> &'static str {
        match self.calibration {
            BrightnessCalibration::FromWebcam => {
                "stop setting brightness from webcam light; keep the current level"
            }
            BrightnessCalibration::Fixed => "set brightness from the light the webcam sees",
        }
    }
}

impl From<&AdapterPower> for SwitchPosition {
    fn from(adapter_power: &AdapterPower) -> Self {
        match adapter_power {
            AdapterPower::On(_) | AdapterPower::SwitchingOn => SwitchPosition::On,
            AdapterPower::Off | AdapterPower::SwitchingOff => SwitchPosition::Off,
        }
    }
}

impl ToggleableSource for X3dCachePreference {
    type ToggleInputs = ();

    fn toggled_value(&self) -> Self {
        self.other()
    }

    fn apply_toggle(
        &self,
        (): (),
    ) -> impl Future<Output = Result<(), FileReadError>> + Send + 'static {
        let wanted_preference = self.other();
        async move { write_x3d_cache_preference(wanted_preference) }
    }

    fn switch_position(&self) -> SwitchPosition {
        match self {
            X3dCachePreference::Cache => SwitchPosition::On,
            X3dCachePreference::Frequency => SwitchPosition::Off,
        }
    }

    fn press_action_text(&self) -> &'static str {
        match self {
            X3dCachePreference::Cache => "favour the high-clock cores instead",
            X3dCachePreference::Frequency => "favour the stacked-cache cores instead",
        }
    }
}

impl From<ShellBlurDepth> for SwitchPosition {
    fn from(blur_depth: ShellBlurDepth) -> Self {
        match blur_depth {
            ShellBlurDepth::WallpaperOnly => SwitchPosition::On,
            ShellBlurDepth::WindowsBehind => SwitchPosition::Off,
        }
    }
}

impl From<ToastArrangement> for SwitchPosition {
    fn from(toast_arrangement: ToastArrangement) -> Self {
        match toast_arrangement {
            ToastArrangement::BesideSender => SwitchPosition::On,
            ToastArrangement::ScreenCorner => SwitchPosition::Off,
        }
    }
}

impl From<WindowRowLayout> for SwitchPosition {
    fn from(window_row_layout: WindowRowLayout) -> Self {
        match window_row_layout {
            WindowRowLayout::GroupedByLocation => SwitchPosition::On,
            WindowRowLayout::Flat => SwitchPosition::Off,
        }
    }
}

impl From<WindowTitleLength> for SwitchPosition {
    fn from(window_title_length: WindowTitleLength) -> Self {
        match window_title_length {
            WindowTitleLength::Capped => SwitchPosition::On,
            WindowTitleLength::Full => SwitchPosition::Off,
        }
    }
}

impl From<EdgeShadowVisibility> for SwitchPosition {
    fn from(visibility: EdgeShadowVisibility) -> Self {
        match visibility {
            EdgeShadowVisibility::Shown => SwitchPosition::On,
            EdgeShadowVisibility::Hidden => SwitchPosition::Off,
        }
    }
}

impl From<WorkspacesPlacement> for SwitchPosition {
    fn from(placement: WorkspacesPlacement) -> Self {
        match placement {
            WorkspacesPlacement::Sidebar => SwitchPosition::On,
            WorkspacesPlacement::BottomPanel => SwitchPosition::Off,
        }
    }
}

impl From<EmptyWorkspaces> for SwitchPosition {
    fn from(empty_workspaces_mode: EmptyWorkspaces) -> Self {
        match empty_workspaces_mode {
            EmptyWorkspaces::Folded => SwitchPosition::On,
            EmptyWorkspaces::Shown => SwitchPosition::Off,
        }
    }
}
