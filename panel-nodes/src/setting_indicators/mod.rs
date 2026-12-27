use corredo::press_actions::MouseGesture;
use sottomano_shell_themes::{shell_themes::ShellTheme, theme_overrides::ThemeSetting};
use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, dictionary_table},
    value_cells::LabeledValue,
};

use crate::group_indicators::{
    node_tree::{
        ChildEvent, GestureResponse, KeyedChildEvent, Presence, PressNode, panel_node::PanelNode,
    },
    slider_control::ControlMessage,
};

pub mod setting_slider;
pub mod setting_switch;

pub const ORIGIN_TITLE: &str = "Origin";

#[derive(Debug, Clone)]
pub enum SettingMessage {
    Pressed,
    ResetToTheme,
    Controlled(ControlMessage),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SettingSection {
    WriteFailure,
    Readout,
    Origin,
}

pub type SettingPresence<Group> =
    for<'node> fn(<Group as PanelNode>::ChildInput<'node>) -> Presence;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SettingOrigin<Value> {
    Unthemed,
    FromTheme(ShellTheme),
    Overridden {
        theme: ShellTheme,
        theme_value: Value,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeDeviation {
    Unchanged,
    Overridden,
}

impl<Value> From<&SettingOrigin<Value>> for ThemeDeviation {
    fn from(origin: &SettingOrigin<Value>) -> Self {
        match origin {
            SettingOrigin::Unthemed | SettingOrigin::FromTheme(_) => ThemeDeviation::Unchanged,
            SettingOrigin::Overridden { .. } => ThemeDeviation::Overridden,
        }
    }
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

    pub fn section(self, readout: impl FnOnce(Value) -> String) -> Section {
        let origin_text = match self {
            SettingOrigin::Unthemed => "not part of a theme".to_owned(),
            SettingOrigin::FromTheme(theme) => format!("{} theme", theme.name()),
            SettingOrigin::Overridden { theme, theme_value } => format!(
                "your change ({} theme: {})",
                theme.name(),
                readout(theme_value)
            ),
        };
        Section::shell_table(
            ORIGIN_TITLE,
            dictionary_table([LabeledValue::new("From", origin_text)]),
        )
    }
}

fn with_theme_reset<Node: PanelNode<Message = SettingMessage>, State>(
    presses: &[PressNode<Node, State>],
) -> Vec<PressNode<Node, State>> {
    presses
        .iter()
        .map(|press| PressNode {
            gesture: press.gesture,
            does: press.does,
            respond: press.respond,
        })
        .chain([PressNode {
            gesture: MouseGesture::RightClick,
            does: "reset to the theme's value",
            respond: |_node, _state, _input, _config| {
                GestureResponse::Sends(SettingMessage::ResetToTheme)
            },
        }])
        .collect()
}

#[must_use]
pub const fn controlled_setting<Key>(
    key: Key,
    control: ControlMessage,
) -> KeyedChildEvent<Key, SettingMessage> {
    KeyedChildEvent {
        key,
        event: ChildEvent::Node(SettingMessage::Controlled(control)),
    }
}
