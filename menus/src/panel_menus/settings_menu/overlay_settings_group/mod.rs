use iced::Task;
pub use sottomano_surfaces::notification_toasts::toast_preferences::ToastArrangement;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
    shell_theme::{
        indicator_state::{Activity, IndicatorState},
        shell_layer_appearance::ShellLayer,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{
            ExpansionChange, IndicatorGroupContent, IndicatorGroupExpansion,
            IndicatorGroupExpansionMessage, IndicatorListing,
        },
        toggle_control::{IconToggle, SwitchPosition, SwitchPresses},
    },
    panel_menus::{
        menu_update::{MenuUpdate, ShellRequest},
        settings_menu::layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
    },
};

pub enum Action {
    Run(Task<OverlaySettingsMessage>),
    ToggleToastArrangement,
}

impl From<Action> for MenuUpdate<OverlaySettingsMessage> {
    fn from(action: Action) -> Self {
        match action {
            Action::Run(task) => task.into(),
            Action::ToggleToastArrangement => MenuUpdate::from(ShellRequest::Notification(
                NotificationMessage::Preference(ToastPreferenceMessage::ToggleToastArrangement),
            )),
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

fn toast_spatial_layout_toggle(toast_arrangement: ToastArrangement) -> IconToggle {
    IconToggle::new(
        "Toast spatial layout",
        match toast_arrangement {
            ToastArrangement::BesideSender => Phosphor::TextAlignCenter(Weight::Regular),
            ToastArrangement::ScreenCorner => Phosphor::TextAlignRight(Weight::Regular),
        },
        toast_arrangement,
        SwitchPresses {
            turning_on: "show notifications beside the window that sent them",
            turning_off: "show notifications in the screen corner",
        },
    )
}

#[derive(Debug, Clone)]
pub enum OverlaySettingsMessage {
    Expansion(IndicatorGroupExpansionMessage),
    ToggleToastSpatialLayout,
    Appearance(AppearanceMessage),
}

pub struct OverlaySettingsGroup {
    expansion: IndicatorGroupExpansion,
    pub layer: LayerAppearanceControls,
}

impl Default for OverlaySettingsGroup {
    fn default() -> Self {
        Self {
            expansion: IndicatorGroupExpansion::default(),
            layer: LayerAppearanceControls::new(ShellLayer::Overlays),
        }
    }
}

impl OverlaySettingsGroup {
    pub fn load() -> Task<OverlaySettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Overlays).map(OverlaySettingsMessage::Appearance)
    }

    pub fn collapse(&mut self) {
        if self.expansion.collapse() == ExpansionChange::JustCollapsed {
            self.layer.close();
        }
    }

    pub fn update(&mut self, msg: OverlaySettingsMessage) -> Action {
        match msg {
            OverlaySettingsMessage::Expansion(menu) => {
                if self.expansion.update(menu) == ExpansionChange::JustCollapsed {
                    self.layer.close();
                }
                Action::Run(Task::none())
            }
            OverlaySettingsMessage::ToggleToastSpatialLayout => Action::ToggleToastArrangement,
            OverlaySettingsMessage::Appearance(msg) => Action::Run(
                self.layer
                    .update(msg)
                    .map(OverlaySettingsMessage::Appearance),
            ),
        }
    }

    pub fn group_content<'view>(
        &'view self,
        config: &'view Config,
        toast_arrangement: ToastArrangement,
    ) -> IndicatorGroupContent<'view> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::OverlaySettings,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::OverlaySettings.title(),
                Phosphor::Stack(Weight::Regular).into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            OverlaySettingsMessage::Expansion,
            IndicatorListing::Listed(
                self.layer
                    .indicators(config, OverlaySettingsMessage::Appearance)
                    .into_iter()
                    .chain([GroupIndicator::toggle(
                        toast_spatial_layout_toggle(toast_arrangement),
                        OverlaySettingsMessage::ToggleToastSpatialLayout,
                    )])
                    .collect(),
            ),
        )
    }
}
