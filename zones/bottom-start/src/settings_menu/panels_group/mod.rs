mod panels_update;

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
            PanelNode,
        },
        slider_control::{ControlMessage, SliderControl},
        toggle_control::SwitchPresses,
    },
    layer_appearance_controls::{AppearanceMessage, LayerAppearanceControls},
    panel_layout::GroupCollapsing,
    setting_rows::{
        SettingOrigin,
        setting_slider_row::{SettingSliderRow, SliderRowMessage},
        setting_switch_row::{SettingSwitchRow, SwitchRowFromParent, SwitchRowMessage},
    },
};
use sottomano_shell_themes::{
    layer_appearance::ShellLayer,
    shell_appearance::{PanelContrast, PanelFraming, PanelGroupFraming},
    theme_overrides::PanelFramingOverrides,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, sqlite_singleton_flag},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

const DISCONNECTED_GROUPS_NAME: &str = "Disconnected groups";
const STAY_EXPANDED_NAME: &str = "Stay expanded";

#[derive(Debug, Clone)]
pub enum PanelsMessage {
    DisconnectedGroups(SwitchRowMessage),
    StayExpanded(SwitchRowMessage),
    FloatOffset(SliderRowMessage),
    Appearance(AppearanceMessage),
    CollapsingLoaded(GroupCollapsing),
    ThemeFramingChanged {
        theme_framing: PanelFraming,
        theme_contrast: PanelContrast,
    },
    FramingOverridesAdopted(PanelFramingOverrides),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PanelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        PanelsMessage::State(message)
    }
}

pub struct PanelsGroup {
    pub theme_framing: PanelFraming,
    pub theme_contrast: PanelContrast,
    pub framing_overrides: PanelFramingOverrides,
    pub group_collapsing: GroupCollapsing,
    pub float_offset: SettingSliderRow,
    pub disconnected_groups: SettingSwitchRow<PanelGroupFraming>,
    pub stay_expanded: SettingSwitchRow<GroupCollapsing>,
    pub layer: LayerAppearanceControls,
    pub state: GroupState,
}

impl Default for PanelsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Panels));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        let float_offset = SliderControl::new(
            "Float offset",
            0.0..=24.0,
            Phosphor::ArrowsIn(Weight::Regular),
        )
        .icon_only()
        .readout(|value, _| format!("{} px", value.round()));
        let layer = LayerAppearanceControls::new(ShellLayer::Panels, &state);
        let mut panels_group = Self {
            theme_framing: PanelFraming {
                group_framing: PanelGroupFraming::Joined,
                float_offset_px: 0.0,
            },
            theme_contrast: PanelContrast::Regular,
            framing_overrides: PanelFramingOverrides::default(),
            group_collapsing: GroupCollapsing::OnFocusLoss,
            float_offset: SettingSliderRow {
                state: IndicatorState::from(
                    state.row_key(&NodeName::Named(float_offset.name.clone())),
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
            layer,
            state,
        };
        panels_group.resample_float_offset();
        panels_group
    }
}

impl PanelsGroup {
    pub fn load() -> Task<PanelsMessage> {
        Task::perform(
            sqlite_singleton_flag::load(GroupCollapsing::OnFocusLoss),
            PanelsMessage::CollapsingLoaded,
        )
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Panels.title())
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
    pub fn group_framing(&self) -> PanelGroupFraming {
        self.framing_overrides
            .group_framing
            .resolved(self.theme_framing.group_framing)
    }

    #[must_use]
    pub fn framing(&self) -> PanelFraming {
        PanelFraming {
            group_framing: self.group_framing(),
            float_offset_px: self.float_offset_px(),
        }
    }

    fn resample_float_offset(&mut self) {
        self.float_offset.slider.update(ControlMessage::Sample(
            self.framing_overrides
                .float_offset_px
                .resolved(self.theme_framing.float_offset_px),
        ));
    }

    fn float_offset_origin(&self) -> SettingOrigin<f32> {
        SettingOrigin::themed(
            self.layer.theme,
            self.framing_overrides.float_offset_px,
            self.theme_framing.float_offset_px,
        )
    }

    fn disconnected_groups_input(&self) -> SwitchRowFromParent<PanelGroupFraming> {
        SwitchRowFromParent {
            setting: self.group_framing(),
            origin: SettingOrigin::themed(
                self.layer.theme,
                self.framing_overrides.group_framing,
                self.theme_framing.group_framing,
            ),
        }
    }

    fn stay_expanded_input(&self) -> SwitchRowFromParent<GroupCollapsing> {
        SwitchRowFromParent {
            setting: self.group_collapsing,
            origin: SettingOrigin::Unthemed,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PanelsMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        self.layer
            .rows_view(config, clock, layout, &self.state)
            .into_iter()
            .map(|row| row.map(PanelsMessage::Appearance))
            .chain([
                self.float_offset.state.menu_item(
                    self.float_offset
                        .view(
                            config,
                            clock,
                            place,
                            self.float_offset_origin(),
                            &self.state,
                        )
                        .map(PanelsMessage::FloatOffset),
                    &self.state,
                ),
                self.disconnected_groups.state.menu_item(
                    self.disconnected_groups
                        .view(
                            config,
                            clock,
                            place,
                            self.disconnected_groups_input(),
                            &self.state,
                        )
                        .map(PanelsMessage::DisconnectedGroups),
                    &self.state,
                ),
                self.stay_expanded.state.menu_item(
                    self.stay_expanded
                        .view(
                            config,
                            clock,
                            place,
                            self.stay_expanded_input(),
                            &self.state,
                        )
                        .map(PanelsMessage::StayExpanded),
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
            name if *name == self.float_offset.name() => Some(self.float_offset.hover_card(
                config,
                clock,
                self.float_offset_origin(),
                &self.state,
            )),
            name if *name == self.disconnected_groups.name() => {
                Some(self.disconnected_groups.hover_card(
                    config,
                    clock,
                    self.disconnected_groups_input(),
                    &self.state,
                ))
            }
            name if *name == self.stay_expanded.name() => Some(self.stay_expanded.hover_card(
                config,
                clock,
                self.stay_expanded_input(),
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
    ) -> NodeAction<PanelsMessage> {
        let switch_state = || SwitchRowMessage::State(message.clone());
        NodeAction::Batch(vec![
            self.layer
                .forward_to_rows(message, config, clock, &self.state)
                .map(PanelsMessage::Appearance),
            self.float_offset
                .update(
                    SliderRowMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(PanelsMessage::FloatOffset),
            self.disconnected_groups
                .update(switch_state(), config, clock, &self.state)
                .map(PanelsMessage::DisconnectedGroups),
            self.stay_expanded
                .update(switch_state(), config, clock, &self.state)
                .map(PanelsMessage::StayExpanded),
        ])
    }
}
