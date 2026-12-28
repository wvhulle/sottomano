use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeOpening,
            NodeStateMessage, Presence, panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    menu_update::ShellRequest,
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_shell_themes::layer_appearance::ShellLayer;
pub use sottomano_surfaces::notification_toasts::toast_preferences::ToastArrangement;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::notification_popup_indicators::NotificationPopupIndicatorKey,
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
};
use sottomano_toml_config::Config;

#[derive(Debug, Clone)]
pub enum NotificationPopupsMessage {
    Appearance(AppearanceMessage),
    Indicator(KeyedChildEvent<NotificationPopupIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct NotificationPopupsInput<'parent> {
    pub layer: &'parent LayerAppearanceControls,
    pub toast_arrangement: ToastArrangement,
}

impl<'parent> From<NotificationPopupsInput<'parent>> for &'parent LayerAppearanceControls {
    fn from(input: NotificationPopupsInput<'parent>) -> Self {
        input.layer
    }
}

pub struct NotificationPopupsGroup {
    pub layer: LayerAppearanceControls,
    pub indicators: ChildNodes<NotificationPopupsGroup>,
    pub state: GroupState,
}

impl Default for NotificationPopupsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::NotificationPopups,
        ));
        let indicators =
            layer_indicators::<NotificationPopupsGroup>(&state, |_input| Presence::Listed).quiet(
                &state,
                NotificationPopupIndicatorKey::ToastLayout,
                SettingSwitch::<NotificationPopupsGroup>::new(
                    NotificationPopupIndicatorKey::ToastLayout.title(),
                    |position| match position {
                        SwitchPosition::On => Phosphor::TextAlignCenter(Weight::Regular),
                        SwitchPosition::Off => Phosphor::TextAlignRight(Weight::Regular),
                    },
                    SwitchPresses {
                        turning_on: "show notifications beside the window that sent them",
                        turning_off: "show notifications in the screen corner",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.toast_arrangement)),
                ),
            );
        Self {
            layer: LayerAppearanceControls::from(ShellLayer::Notifications),
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<NotificationPopupIndicatorKey, SettingMessage>>
    for NotificationPopupsMessage
{
    fn from(event: KeyedChildEvent<NotificationPopupIndicatorKey, SettingMessage>) -> Self {
        NotificationPopupsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for NotificationPopupsMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationPopupsMessage::State(message)
    }
}

impl Index<NotificationPopupIndicatorKey> for NotificationPopupsGroup {
    type Output = dyn IndicatorNode<NotificationPopupsGroup>;

    fn index(&self, key: NotificationPopupIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for NotificationPopupsGroup {
    type ChildKey = NotificationPopupIndicatorKey;
    type Child = dyn IndicatorNode<NotificationPopupsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = NotificationPopupsInput<'parent>;
    type Message = NotificationPopupsMessage;

    fn child_keys(&self) -> impl Iterator<Item = NotificationPopupIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for NotificationPopupsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::NotificationPopups.title())
    }
}

impl NotificationPopupsGroup {
    const fn input(&self, toast_arrangement: ToastArrangement) -> NotificationPopupsInput<'_> {
        NotificationPopupsInput {
            layer: &self.layer,
            toast_arrangement,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        toast_arrangement: ToastArrangement,
    ) -> Vec<MenuItem<'node, NotificationPopupsMessage>> {
        self.indicators.menu_rows(
            self.input(toast_arrangement),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        toast_arrangement: ToastArrangement,
    ) -> Element<'node, NotificationPopupsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Stack(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(toast_arrangement),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        toast_arrangement: ToastArrangement,
    ) -> CardOffer {
        self.indicators
            .named_card(row, self.input(toast_arrangement), config, clock)
    }

    fn change_setting(
        &mut self,
        key: NotificationPopupIndicatorKey,
        message: SettingMessage,
    ) -> NodeAction<NotificationPopupsMessage> {
        match key {
            NotificationPopupIndicatorKey::Layer(layer_key) => self
                .layer
                .update(layer_key, message)
                .map(NotificationPopupsMessage::Indicator),
            NotificationPopupIndicatorKey::ToastLayout => match message {
                SettingMessage::Pressed => NodeAction::Shell(ShellRequest::Notification(
                    NotificationMessage::Preference(ToastPreferenceMessage::ToggleToastArrangement),
                )),
                SettingMessage::ResetToTheme | SettingMessage::Controlled(_) => NodeAction::None,
            },
        }
    }

    pub fn update(
        &mut self,
        message: NotificationPopupsMessage,
    ) -> NodeAction<NotificationPopupsMessage> {
        match message {
            NotificationPopupsMessage::Appearance(message) => {
                self.layer.adopt(message);
                NodeAction::None
            }
            NotificationPopupsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => self.change_setting(key, message),
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            NotificationPopupsMessage::State(message) => {
                let changed = self.indicators.state_changed(message, &mut self.state);
                if self.state.opening() == NodeOpening::Closed {
                    self.layer.close();
                }
                changed
            }
        }
    }
}
