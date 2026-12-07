mod panel_settings_update;
mod setting_switch_toggles;
mod sqlite_panel_layout;

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::shell_layer_appearance::ShellLayer,
    window_list::{WindowRowLayout, WindowTitleLength, workspace_window_rows::WindowList},
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowInput, SwitchRowMessage},
    },
    group_indicators::{
        node_tree::{
            GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelNode,
        },
        slider_control::{ControlMessage, SliderControl},
        toggle_control::SwitchPresses,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelGroupFraming {
    Joined,
    Disconnected,
}

impl PanelGroupFraming {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            PanelGroupFraming::Joined => PanelGroupFraming::Disconnected,
            PanelGroupFraming::Disconnected => PanelGroupFraming::Joined,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupCollapsing {
    OnFocusLoss,
    StayExpanded,
}

impl GroupCollapsing {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            GroupCollapsing::OnFocusLoss => GroupCollapsing::StayExpanded,
            GroupCollapsing::StayExpanded => GroupCollapsing::OnFocusLoss,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelLayout {
    pub group_framing: PanelGroupFraming,
    pub group_collapsing: GroupCollapsing,
    pub float_offset_px: f32,
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self {
            group_framing: PanelGroupFraming::Joined,
            group_collapsing: GroupCollapsing::OnFocusLoss,
            float_offset_px: 0.0,
        }
    }
}

const DISCONNECTED_GROUPS_NAME: &str = "Disconnected groups";
const STAY_EXPANDED_NAME: &str = "Stay expanded";
const WINDOW_ROW_LAYOUT_NAME: &str = "Group windows by directory";
const WINDOW_TITLE_LENGTH_NAME: &str = "Cap window titles";

#[derive(Debug, Clone)]
pub enum PanelSettingsMessage {
    DisconnectedGroups(SwitchRowMessage),
    StayExpanded(SwitchRowMessage),
    WindowRowLayout(SwitchRowMessage),
    WindowTitleLength(SwitchRowMessage),
    FloatOffset(SliderRowMessage),
    Appearance(AppearanceMessage),
    LayoutAdopted(PanelLayout),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PanelSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        PanelSettingsMessage::State(message)
    }
}

pub struct PanelSettingsGroup {
    pub group_framing: PanelGroupFraming,
    pub group_collapsing: GroupCollapsing,
    pub float_offset: SettingSliderRow,
    pub disconnected_groups: SettingSwitchRow<PanelGroupFraming>,
    pub stay_expanded: SettingSwitchRow<GroupCollapsing>,
    pub window_row_layout: SettingSwitchRow<WindowRowLayout>,
    pub window_title_length: SettingSwitchRow<WindowTitleLength>,
    pub layer: LayerAppearanceControls,
    pub state: GroupState,
}

impl Default for PanelSettingsGroup {
    fn default() -> Self {
        let defaults = PanelLayout::default();
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::PanelSettings,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        let float_offset = SliderControl::new(
            "Float offset",
            0.0..=24.0,
            Phosphor::ArrowsIn(Weight::Regular),
        )
        .icon_only()
        .readout(|value, _| format!("{} px", value.round()));
        let mut panel_settings_group = Self {
            group_framing: defaults.group_framing,
            group_collapsing: defaults.group_collapsing,
            float_offset: SettingSliderRow {
                state: IndicatorState::from(
                    state.row_key(NodeName::Named(float_offset.name.clone())),
                ),
                slider: float_offset,
            },
            disconnected_groups: SettingSwitchRow {
                name: DISCONNECTED_GROUPS_NAME,
                glyph: |_| Phosphor::Pill(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "draw each group in its own frame",
                    turning_off: "join the groups into one panel",
                },
                state: row_state(DISCONNECTED_GROUPS_NAME),
            },
            stay_expanded: SettingSwitchRow {
                name: STAY_EXPANDED_NAME,
                glyph: |_| Phosphor::PushPin(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "keep groups open until their handle is clicked",
                    turning_off: "collapse groups when another window takes focus",
                },
                state: row_state(STAY_EXPANDED_NAME),
            },
            window_row_layout: SettingSwitchRow {
                name: WINDOW_ROW_LAYOUT_NAME,
                glyph: |_| Phosphor::Folders(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "enclose neighbouring windows from one directory under one heading",
                    turning_off: "show every window on its own with its directory",
                },
                state: row_state(WINDOW_ROW_LAYOUT_NAME),
            },
            window_title_length: SettingSwitchRow {
                name: WINDOW_TITLE_LENGTH_NAME,
                glyph: |_| Phosphor::Scissors(Weight::Regular),
                presses: SwitchPresses {
                    turning_on: "cut long window titles off at the configured width",
                    turning_off: "show every window title in full",
                },
                state: row_state(WINDOW_TITLE_LENGTH_NAME),
            },
            layer: LayerAppearanceControls::new(ShellLayer::Panels, &state),
            state,
        };
        panel_settings_group.adopt_layout(defaults);
        panel_settings_group
    }
}

impl PanelSettingsGroup {
    pub fn load() -> Task<PanelSettingsMessage> {
        Task::batch([
            Task::perform(
                sqlite_panel_layout::load(),
                PanelSettingsMessage::LayoutAdopted,
            ),
            LayerAppearanceControls::load(ShellLayer::Panels).map(PanelSettingsMessage::Appearance),
        ])
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::PanelSettings.title())
    }

    #[must_use]
    pub fn float_offset_px(&self) -> f32 {
        self.float_offset
            .slider
            .expanding_slider
            .synced_value
            .reported_value()
    }

    #[must_use]
    pub fn panel_layout(&self) -> PanelLayout {
        PanelLayout {
            group_framing: self.group_framing,
            group_collapsing: self.group_collapsing,
            float_offset_px: self.float_offset_px(),
        }
    }

    fn adopt_layout(&mut self, panel_layout: PanelLayout) {
        self.group_framing = panel_layout.group_framing;
        self.group_collapsing = panel_layout.group_collapsing;
        self.float_offset
            .slider
            .update(ControlMessage::Sample(panel_layout.float_offset_px));
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        window_list: &WindowList,
    ) -> Vec<MenuItem<'node, PanelSettingsMessage>> {
        let place = NodePlace::MenuRow(layout);
        self.layer
            .rows_view(config, clock, layout)
            .into_iter()
            .map(|row| row.map(PanelSettingsMessage::Appearance))
            .chain([
                self.float_offset.state.menu_item(
                    self.float_offset
                        .view(config, clock, place)
                        .map(PanelSettingsMessage::FloatOffset),
                ),
                self.disconnected_groups.state.menu_item(
                    self.disconnected_groups
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: self.group_framing,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::DisconnectedGroups),
                ),
                self.stay_expanded.state.menu_item(
                    self.stay_expanded
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: self.group_collapsing,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::StayExpanded),
                ),
                self.window_row_layout.state.menu_item(
                    self.window_row_layout
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: window_list.row_layout,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::WindowRowLayout),
                ),
                self.window_title_length.state.menu_item(
                    self.window_title_length
                        .view(
                            config,
                            clock,
                            SwitchRowInput {
                                setting: window_list.title_length,
                                place,
                            },
                        )
                        .map(PanelSettingsMessage::WindowTitleLength),
                ),
            ])
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        window_list: &WindowList,
        _clock: Clock,
    ) -> Option<HoverCard> {
        if let Some(card) = self.layer.card(row, config) {
            return Some(card);
        }
        match row {
            name if *name == self.float_offset.name() => Some(
                self.float_offset
                    .gestures(config, NodePlace::PanelItem)
                    .hover_card(self.float_offset.slider.readout_hover_card()),
            ),
            name if *name == self.disconnected_groups.name() => Some(
                self.disconnected_groups
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.group_framing,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            name if *name == self.stay_expanded.name() => Some(
                self.stay_expanded
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: self.group_collapsing,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            name if *name == self.window_row_layout.name() => Some(
                self.window_row_layout
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: window_list.row_layout,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            name if *name == self.window_title_length.name() => Some(
                self.window_title_length
                    .gestures(
                        config,
                        SwitchRowInput {
                            setting: window_list.title_length,
                            place: NodePlace::PanelItem,
                        },
                    )
                    .hover_card(Vec::new()),
            ),
            _ => None,
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelSettingsMessage> {
        let switch_state = || SwitchRowMessage::State(message.clone());
        NodeAction::Batch(vec![
            self.layer
                .forward_to_rows(message, config, clock)
                .map(PanelSettingsMessage::Appearance),
            self.float_offset
                .update(SliderRowMessage::State(message.clone()), config, clock)
                .map(PanelSettingsMessage::FloatOffset),
            self.disconnected_groups
                .update(switch_state(), config, clock)
                .map(PanelSettingsMessage::DisconnectedGroups),
            self.stay_expanded
                .update(switch_state(), config, clock)
                .map(PanelSettingsMessage::StayExpanded),
            self.window_row_layout
                .update(switch_state(), config, clock)
                .map(PanelSettingsMessage::WindowRowLayout),
            self.window_title_length
                .update(switch_state(), config, clock)
                .map(PanelSettingsMessage::WindowTitleLength),
        ])
    }
}
