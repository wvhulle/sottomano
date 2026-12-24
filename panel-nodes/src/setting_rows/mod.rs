use std::borrow::Cow;

use corredo::press_actions::MouseGesture;
use iced::Element;
use sottomano_shell_themes::{shell_themes::ShellTheme, theme_overrides::ThemeSetting};
use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, dictionary_table},
    value_cells::LabeledValue,
};

use crate::group_indicators::node_tree::{GestureResponse, NodeGesture, PinState};

pub mod setting_radio_row;
pub mod setting_slider_row;
pub mod setting_switch_row;

pub fn pinned_view<'node, Message: 'node>(
    pin: PinState,
    view: impl FnOnce() -> Element<'node, Message>,
) -> Vec<Element<'node, Message>> {
    match pin {
        PinState::Pinned => vec![view()],
        PinState::Unpinned => Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingOrigin<Value> {
    Unthemed,
    FromTheme(ShellTheme),
    Overridden {
        theme: ShellTheme,
        theme_value: Value,
    },
}

impl<Value> SettingOrigin<Value> {
    pub fn themed<Stored: Copy>(
        theme: ShellTheme,
        setting: ThemeSetting<Stored>,
        theme_value: Value,
    ) -> Self {
        match setting {
            ThemeSetting::FromTheme => SettingOrigin::FromTheme(theme),
            ThemeSetting::Overridden(_) => SettingOrigin::Overridden { theme, theme_value },
        }
    }

    pub fn sections(self, readout: impl FnOnce(Value) -> String) -> Vec<Section> {
        let origin_text = match self {
            SettingOrigin::Unthemed => return Vec::new(),
            SettingOrigin::FromTheme(theme) => format!("{} theme", theme.name()),
            SettingOrigin::Overridden { theme, theme_value } => format!(
                "your change ({} theme: {})",
                theme.name(),
                readout(theme_value)
            ),
        };
        vec![Section::shell_table(
            "Origin",
            dictionary_table([LabeledValue::new("From", origin_text)]),
        )]
    }

    pub fn reset_gestures<'node, Message>(
        &self,
        reset: Message,
    ) -> Vec<NodeGesture<'node, Message>> {
        match self {
            SettingOrigin::Unthemed | SettingOrigin::FromTheme(_) => Vec::new(),
            SettingOrigin::Overridden { theme, .. } => vec![NodeGesture {
                gesture: MouseGesture::RightClick,
                does: Cow::Owned(format!("reset to the {} theme value", theme.name())),
                response: GestureResponse::Sends(reset),
            }],
        }
    }
}
