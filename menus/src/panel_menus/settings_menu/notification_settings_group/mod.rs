use iced::Task;
pub use sottomano_surfaces::notification_toasts::toast_preferences::ToastArrangement;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
    shell_theme::{shell_layer_appearance::ShellLayer, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
        toggle_control::{IconToggle, SwitchPosition, SwitchPresses, ToggleIndicator},
    },
    panel_menus::{
        menu_update::{MenuUpdate, ShellRequest},
        settings_menu::layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
    },
};

pub enum Action {
    Run(Task<NotificationSettingsMessage>),
    ToggleToastArrangement,
}

impl From<Action> for MenuUpdate<NotificationSettingsMessage> {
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
pub enum NotificationSettingsMessage {
    ToggleToastSpatialLayout,
    Appearance(AppearanceMessage),
}

pub struct NotificationSettingsGroup {
    pub layer: LayerAppearanceControls,
}

impl Default for NotificationSettingsGroup {
    fn default() -> Self {
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Notifications),
        }
    }
}

impl NotificationSettingsGroup {
    pub fn load() -> Task<NotificationSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Notifications)
            .map(NotificationSettingsMessage::Appearance)
    }

    pub fn group_collapsed(&mut self) {
        self.layer.close();
    }

    pub fn update(&mut self, msg: NotificationSettingsMessage) -> Action {
        match msg {
            NotificationSettingsMessage::ToggleToastSpatialLayout => Action::ToggleToastArrangement,
            NotificationSettingsMessage::Appearance(msg) => Action::Run(
                self.layer
                    .update(msg)
                    .map(NotificationSettingsMessage::Appearance),
            ),
        }
    }
}

#[derive(Clone, Copy)]
pub struct NotificationSettingsPanel<'model> {
    pub notification_settings: &'model NotificationSettingsGroup,
    pub toast_arrangement: ToastArrangement,
}

impl<'model> PanelNode<'model> for NotificationSettingsPanel<'model> {
    type Message = NotificationSettingsMessage;
    type Interaction = NotificationSettingsMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::NotificationSettings.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Stack(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        self.notification_settings
            .layer
            .nodes(NotificationSettingsMessage::Appearance)
            .into_iter()
            .chain([ErasedIndicator(ToggleIndicator {
                toggle: toast_spatial_layout_toggle(self.toast_arrangement),
                interaction: NotificationSettingsMessage::ToggleToastSpatialLayout,
                card: Vec::new(),
            })
            .into()])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for NotificationSettingsPanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::NotificationSettings)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::NotificationSettings.title()),
            status: StatusLook::default(),
        })
    }
}
