use iced::futures::TryFutureExt;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, hover_card_body::Section},
    indicator_group_identity::NodeName,
};
use sottomano_system_commands::screen_brightness_color::umbra_mode_writes;
use sottomano_system_readings::{
    SnapshotSource,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkMode},
    system_protocol_clients::shell_command_output::WatchedCommandError,
};
use sottomano_toml_config::Config;

use super::{DarkModeGroup, DarkModeInteraction, DarkModeSource};
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Press, Refresh},
        toggle_control::{SwitchPosition, ToggleableSource},
    },
    panel_menus::display_menu::dark_mode_group::DarkModeMessage,
};

impl ToggleableSource for DarkMode {
    fn toggled_value(&self) -> Self {
        DarkMode {
            color_mode: self.color_mode.opposite_mode(),
        }
    }

    fn apply_toggle(
        &self,
    ) -> impl Future<Output = Result<(), WatchedCommandError>> + Send + 'static {
        umbra_mode_writes::toggle_mode().map_err(WatchedCommandError::from)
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

pub struct ColorModeSwitch<'model> {
    pub dark_mode: &'model DarkModeGroup,
}

impl<'model> PanelNode<'model> for ColorModeSwitch<'model> {
    type Message = DarkModeMessage;
    type Interaction = DarkModeInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(DarkMode::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self
                .dark_mode
                .mode_toggle
                .sample
                .get()
                .map(|mode| mode.color_mode)
            {
                Some(ColorMode::Light) => Phosphor::Sun(Weight::Regular).into(),
                Some(ColorMode::Dark) | None => Phosphor::Moon(Weight::Regular).into(),
            },
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.dark_mode.mode_toggle.hover_card()
    }
}

impl<'model> Indicator<'model> for ColorModeSwitch<'model> {
    type Reading = DarkMode;

    fn reading(&self) -> Held<'model, DarkMode> {
        Held::from(&self.dark_mode.mode_toggle.sample)
    }

    fn pressed(
        &self,
        mode: &'model DarkMode,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, DarkModeInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: mode.switch_position(),
                does: mode.press_action_text(),
                interaction: DarkModeInteraction::ModeTogglePressed,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<DarkModeMessage, DarkModeInteraction> {
        Refresh::Interaction(DarkModeInteraction::Refresh(DarkModeSource::Mode))
    }
}
