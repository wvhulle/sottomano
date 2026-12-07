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
};
use sottomano_toml_config::Config;

use crate::{
    bottom_start_zone::settings_menu::{
        layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelNode,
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

#[derive(Debug, Clone)]
pub enum PanelSettingsMessage {
    DisconnectedGroups(SwitchRowMessage),
    StayExpanded(SwitchRowMessage),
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
    ) -> Vec<MenuItem<'node, PanelSettingsMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        self.layer
            .rows_view(config, clock, layout, &self.state)
            .into_iter()
            .map(|row| row.map(PanelSettingsMessage::Appearance))
            .chain([
                self.float_offset.state.menu_item(
                    self.float_offset
                        .view(config, clock, place, (), &self.state)
                        .map(PanelSettingsMessage::FloatOffset),
                    &self.state,
                ),
                self.disconnected_groups.state.menu_item(
                    self.disconnected_groups
                        .view(
                            config,
                            clock,
                            place,
                            SwitchRowFromParent {
                                setting: self.group_framing,
                            },
                            &self.state,
                        )
                        .map(PanelSettingsMessage::DisconnectedGroups),
                    &self.state,
                ),
                self.stay_expanded.state.menu_item(
                    self.stay_expanded
                        .view(
                            config,
                            clock,
                            place,
                            SwitchRowFromParent {
                                setting: self.group_collapsing,
                            },
                            &self.state,
                        )
                        .map(PanelSettingsMessage::StayExpanded),
                    &self.state,
                ),
            ])
            .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> Option<HoverCard> {
        if let Some(card) = self.layer.card(row, config, clock, &self.state) {
            return Some(card);
        }
        match row {
            name if *name == self.float_offset.name() => {
                Some(self.float_offset.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.disconnected_groups.name() => {
                Some(self.disconnected_groups.hover_card(
                    config,
                    clock,
                    SwitchRowFromParent {
                        setting: self.group_framing,
                    },
                    &self.state,
                ))
            }
            name if *name == self.stay_expanded.name() => Some(self.stay_expanded.hover_card(
                config,
                clock,
                SwitchRowFromParent {
                    setting: self.group_collapsing,
                },
                &self.state,
            )),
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
                .forward_to_rows(message, config, clock, &self.state)
                .map(PanelSettingsMessage::Appearance),
            self.float_offset
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(PanelSettingsMessage::FloatOffset),
            self.disconnected_groups
                .update(switch_state(), config, clock, &self.state)
                .map(PanelSettingsMessage::DisconnectedGroups),
            self.stay_expanded
                .update(switch_state(), config, clock, &self.state)
                .map(PanelSettingsMessage::StayExpanded),
        ])
    }
}
