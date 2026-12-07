use corredo::{
    popovers::{MenuItem, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
pub use sottomano_surfaces::notification_toasts::toast_preferences::ToastArrangement;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    notification_toasts::toast_messages::{NotificationMessage, ToastPreferenceMessage},
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
        settings_group_header::{pinned_view, settings_group_header, settings_panel_strip},
    },
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeOpening,
            NodeStateMessage, PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    panel_menus::menu_update::ShellRequest,
};

const TOAST_LAYOUT_NAME: &str = "Toast spatial layout";

impl From<ToastArrangement> for SwitchPosition {
    fn from(toast_arrangement: ToastArrangement) -> Self {
        match toast_arrangement {
            ToastArrangement::BesideSender => SwitchPosition::On,
            ToastArrangement::ScreenCorner => SwitchPosition::Off,
        }
    }
}

fn toast_layout_glyph(toast_arrangement: ToastArrangement) -> Phosphor {
    match toast_arrangement {
        ToastArrangement::BesideSender => Phosphor::TextAlignCenter(Weight::Regular),
        ToastArrangement::ScreenCorner => Phosphor::TextAlignRight(Weight::Regular),
    }
}

#[derive(Debug, Clone)]
pub enum NotificationSettingsMessage {
    ToastLayout(SwitchRowMessage),
    Appearance(AppearanceMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for NotificationSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        NotificationSettingsMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct NotificationSettingsFromParent {
    pub toast_arrangement: ToastArrangement,
}

pub struct NotificationSettingsGroup {
    pub layer: LayerAppearanceControls,
    pub toast_layout: SettingSwitchRow<ToastArrangement>,
    pub state: GroupState,
}

impl Default for NotificationSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::NotificationSettings,
        ));
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Notifications, &state),
            toast_layout: SettingSwitchRow {
                name: TOAST_LAYOUT_NAME,
                glyph: toast_layout_glyph,
                presses: SwitchPresses {
                    turning_on: "show notifications beside the window that sent them",
                    turning_off: "show notifications in the screen corner",
                },
                state: IndicatorState::from(state.row_key(NodeName::fixed(TOAST_LAYOUT_NAME))),
            },
            state,
        }
    }
}

impl NotificationSettingsGroup {
    pub fn load() -> Task<NotificationSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Notifications)
            .map(NotificationSettingsMessage::Appearance)
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::NotificationSettings.title())
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        toast_arrangement: ToastArrangement,
    ) -> Vec<MenuItem<'node, NotificationSettingsMessage>> {
        self.layer
            .rows_view(config, clock, layout, &self.state)
            .into_iter()
            .map(|row| row.map(NotificationSettingsMessage::Appearance))
            .chain([self.toast_layout.state.menu_item(
                self.toast_layout
                    .view(
                        config,
                        clock,
                        DrawPlacement::MenuRow(layout),
                        SwitchRowFromParent {
                            setting: toast_arrangement,
                        },
                        &self.state,
                    )
                    .map(NotificationSettingsMessage::ToastLayout),
                &self.state,
            )])
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        toast_arrangement: ToastArrangement,
        clock: Clock,
    ) -> Option<HoverCard> {
        match self.layer.card(row, config, clock, &self.state) {
            Some(card) => Some(card),
            None if *row == self.toast_layout.name() => Some(self.toast_layout.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: toast_arrangement,
                },
                &self.state,
            )),
            None => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NotificationSettingsMessage> {
        NodeAction::Batch(vec![
            self.layer
                .forward_to_rows(message, config, clock, &self.state)
                .map(NotificationSettingsMessage::Appearance),
            self.toast_layout
                .update(
                    SwitchRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(NotificationSettingsMessage::ToastLayout),
        ])
    }
}

impl NotificationSettingsGroup {
    fn pinned_rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        toast_arrangement: ToastArrangement,
    ) -> Vec<Element<'node, NotificationSettingsMessage>> {
        let place = DrawPlacement::PanelItem;
        self.layer
            .pinned_views(config, clock, &self.state)
            .into_iter()
            .map(|row| row.map(NotificationSettingsMessage::Appearance))
            .chain(pinned_view(
                self.toast_layout.state.effective_pin(&self.state),
                || {
                    self.toast_layout
                        .view(
                            config,
                            clock,
                            place,
                            SwitchRowFromParent {
                                setting: toast_arrangement,
                            },
                            &self.state,
                        )
                        .map(NotificationSettingsMessage::ToastLayout)
                },
            ))
            .collect()
    }
}

impl PanelNode for NotificationSettingsGroup {
    type Message = NotificationSettingsMessage;
    type FromParent<'parent> = NotificationSettingsFromParent;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NotificationSettingsMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => {
                settings_group_header(
                    config,
                    layout,
                    &self.name(),
                    Phosphor::Stack(Weight::Regular).into(),
                    self.state.toggles(config, MenuRowEmphasis::Plain),
                )
            }
            DrawPlacement::PanelItem => settings_panel_strip(
                config,
                Phosphor::Stack(Weight::Regular).into(),
                &self.state,
                self.pinned_rows_view(config, clock, from_parent.toast_arrangement),
            ),
            DrawPlacement::Handle(_) => IconGlyph::from(Phosphor::Stack(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
        }
    }

    fn update(
        &mut self,
        message: NotificationSettingsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NotificationSettingsMessage> {
        match message {
            NotificationSettingsMessage::ToastLayout(SwitchRowMessage::Pressed) => {
                NodeAction::Shell(ShellRequest::Notification(NotificationMessage::Preference(
                    ToastPreferenceMessage::ToggleToastArrangement,
                )))
            }
            NotificationSettingsMessage::ToastLayout(message) => self
                .toast_layout
                .update(message, config, clock, &self.state)
                .map(NotificationSettingsMessage::ToastLayout),
            NotificationSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance, config, clock, &self.state)
                .map(NotificationSettingsMessage::Appearance),
            NotificationSettingsMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            NotificationSettingsMessage::State(message) => {
                let changed = self.state.update(message);
                if self.state.opening() == NodeOpening::Closed {
                    self.layer.close();
                }
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
