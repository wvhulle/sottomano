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
            CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, NodeGestures, NodeStateMessage, Presence,
            panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls, layer_indicators::layer_indicators,
    },
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_shell_themes::layer_appearance::ShellLayer;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::panels_indicators::PanelsIndicatorKey,
};
use sottomano_toml_config::Config;
mod panels_update;

use iced::Task;
use sottomano_panel_nodes::{
    group_indicators::slider_control::{ControlMessage, SliderControl},
    panel_layout::GroupCollapsing,
    setting_indicators::{
        SettingOrigin,
        setting_slider::{SettingSlider, SliderReading},
    },
};
use sottomano_shell_themes::{
    shell_appearance::{PanelContrast, PanelFraming, PanelGroupFraming},
    theme_overrides::PanelFramingOverrides,
};
use sottomano_surfaces::background_runtime::sqlite_singleton_flag;

#[derive(Debug, Clone)]
pub enum PanelsMessage {
    Appearance(AppearanceMessage),
    CollapsingLoaded(GroupCollapsing),
    ThemeFramingChanged {
        theme_framing: PanelFraming,
        theme_contrast: PanelContrast,
    },
    FramingOverridesAdopted(PanelFramingOverrides),
    Indicator(KeyedChildEvent<PanelsIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

pub struct PanelFramingControls {
    pub theme_framing: PanelFraming,
    pub framing_overrides: PanelFramingOverrides,
    pub group_collapsing: GroupCollapsing,
    pub float_offset: SliderControl,
}

#[derive(Clone, Copy)]
pub struct PanelsInput<'parent> {
    pub layer: &'parent LayerAppearanceControls,
    pub framing_controls: &'parent PanelFramingControls,
}

impl<'parent> From<PanelsInput<'parent>> for &'parent LayerAppearanceControls {
    fn from(input: PanelsInput<'parent>) -> Self {
        input.layer
    }
}

pub struct PanelsGroup {
    pub framing_controls: PanelFramingControls,
    pub theme_contrast: PanelContrast,
    pub layer: LayerAppearanceControls,
    pub indicators: ChildNodes<PanelsGroup>,
    pub state: GroupState,
}

impl Default for PanelsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Panels));
        let indicators = layer_indicators::<PanelsGroup>(&state, |_input| Presence::Listed)
            .quiet(
                &state,
                PanelsIndicatorKey::FloatOffset,
                SettingSlider::<PanelsGroup>::new(
                    PanelsIndicatorKey::FloatOffset.title(),
                    |_node, input| {
                        let framing_controls = input.framing_controls;
                        SliderReading {
                            slider: &framing_controls.float_offset,
                            origin: SettingOrigin::themed(
                                input.layer.theme,
                                framing_controls.framing_overrides.float_offset_px,
                                framing_controls.theme_framing.float_offset_px,
                            ),
                        }
                    },
                )
                .resettable(),
            )
            .quiet(
                &state,
                PanelsIndicatorKey::DisconnectedGroups,
                SettingSwitch::<PanelsGroup>::new(
                    PanelsIndicatorKey::DisconnectedGroups.title(),
                    |_position| Phosphor::Pill(Weight::Regular),
                    SwitchPresses {
                        turning_on: "draw each group in its own frame",
                        turning_off: "join the groups into one panel",
                    },
                    |input| {
                        let framing_controls = input.framing_controls;
                        SwitchReading::themed(
                            input.layer.theme,
                            framing_controls.framing_overrides.group_framing,
                            framing_controls.theme_framing.group_framing,
                        )
                    },
                )
                .resettable(),
            )
            .quiet(
                &state,
                PanelsIndicatorKey::StayExpanded,
                SettingSwitch::<PanelsGroup>::new(
                    PanelsIndicatorKey::StayExpanded.title(),
                    |_position| Phosphor::PushPin(Weight::Regular),
                    SwitchPresses {
                        turning_on: "keep groups open until their handle is clicked",
                        turning_off: "collapse groups when another window takes focus",
                    },
                    |input| {
                        SwitchReading::from(SwitchPosition::from(
                            input.framing_controls.group_collapsing,
                        ))
                    },
                ),
            );
        let mut framing_controls = PanelFramingControls {
            theme_framing: PanelFraming {
                group_framing: PanelGroupFraming::Joined,
                float_offset_px: 0.0,
            },
            framing_overrides: PanelFramingOverrides::default(),
            group_collapsing: GroupCollapsing::OnFocusLoss,
            float_offset: SliderControl::new(
                PanelsIndicatorKey::FloatOffset.title(),
                0.0..=24.0,
                Phosphor::ArrowsIn(Weight::Regular),
            )
            .icon_only()
            .readout(|value, _| format!("{} px", value.round())),
        };
        framing_controls.resample_float_offset();
        Self {
            framing_controls,
            theme_contrast: PanelContrast::Regular,
            layer: LayerAppearanceControls::from(ShellLayer::Panels),
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<PanelsIndicatorKey, SettingMessage>> for PanelsMessage {
    fn from(event: KeyedChildEvent<PanelsIndicatorKey, SettingMessage>) -> Self {
        PanelsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PanelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        PanelsMessage::State(message)
    }
}

impl Index<PanelsIndicatorKey> for PanelsGroup {
    type Output = dyn IndicatorNode<PanelsGroup>;

    fn index(&self, key: PanelsIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for PanelsGroup {
    type ChildKey = PanelsIndicatorKey;
    type Child = dyn IndicatorNode<PanelsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = PanelsInput<'parent>;
    type Message = PanelsMessage;

    fn child_keys(&self) -> impl Iterator<Item = PanelsIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for PanelsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Panels.title())
    }
}

impl PanelFramingControls {
    fn resample_float_offset(&mut self) {
        self.float_offset.update(ControlMessage::Sample(
            self.framing_overrides
                .float_offset_px
                .resolved(self.theme_framing.float_offset_px),
        ));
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
    pub fn float_offset_px(&self) -> f32 {
        self.framing_controls
            .float_offset
            .expanding_slider
            .synced_value
            .reported_value()
    }

    #[must_use]
    pub fn group_framing(&self) -> PanelGroupFraming {
        let framing_controls = &self.framing_controls;
        framing_controls
            .framing_overrides
            .group_framing
            .resolved(framing_controls.theme_framing.group_framing)
    }

    #[must_use]
    pub fn framing(&self) -> PanelFraming {
        PanelFraming {
            group_framing: self.group_framing(),
            float_offset_px: self.float_offset_px(),
        }
    }

    const fn input(&self) -> PanelsInput<'_> {
        PanelsInput {
            layer: &self.layer,
            framing_controls: &self.framing_controls,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PanelsMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, PanelsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Rows(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, self.input(), config, clock)
    }
}
