use std::{collections::BTreeMap, fmt::Display, hash::Hash};

use sottomano_shell_themes::layer_appearance::ShellLayer;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_keys::layer_appearance_indicators::LayerIndicatorKey,
};

use super::{LayerAppearanceControls, PERCENT_PER_UNIT};
use crate::{
    group_indicators::{
        node_tree::{IndicatorNode, KeyedChildEvent, NodeStateMessage, panel_node::PanelNode},
        toggle_control::SwitchPresses,
    },
    setting_indicators::{
        SettingMessage, SettingOrigin, SettingPresence,
        setting_slider::{SettingSlider, SliderReading},
        setting_switch::{SettingSwitch, SwitchReading},
    },
};

fn shown_layer<'node, Group: PanelNode>(
    input: Group::ChildInput<'node>,
) -> &'node LayerAppearanceControls
where
    &'node LayerAppearanceControls: From<Group::ChildInput<'node>>,
{
    input.into()
}

pub fn layer_indicators<Group>(
    presence: SettingPresence<Group>,
) -> BTreeMap<Group::ChildKey, Box<dyn IndicatorNode<Group>>>
where
    Group: PanelNode<ChildMessage = SettingMessage> + 'static,
    Group::ChildKey: From<LayerIndicatorKey> + Hash + Display + Send + Sync + 'static,
    Group::Message: Clone
        + Send
        + From<NodeStateMessage>
        + From<KeyedChildEvent<Group::ChildKey, SettingMessage>>,
    for<'node> &'node LayerAppearanceControls: From<Group::ChildInput<'node>>,
{
    let default_layer = LayerAppearanceControls::from(ShellLayer::Panels);
    let indicators: [(Group::ChildKey, Box<dyn IndicatorNode<Group>>); 8] = [
        (
            LayerIndicatorKey::Opacity.into(),
            Box::new(
                SettingSlider::<Group>::new(
                    LayerIndicatorKey::Opacity.title(),
                    &default_layer.opacity,
                    |_node, input| {
                        let layer = shown_layer::<Group>(input);
                        SliderReading {
                            slider: &layer.opacity,
                            origin: SettingOrigin::themed(
                                layer.theme,
                                layer.overrides.opacity,
                                layer.theme_look.frame.opacity * PERCENT_PER_UNIT,
                            ),
                        }
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::CornerRadius.into(),
            Box::new(
                SettingSlider::<Group>::new(
                    LayerIndicatorKey::CornerRadius.title(),
                    &default_layer.corner_radius,
                    |_node, input| {
                        let layer = shown_layer::<Group>(input);
                        SliderReading {
                            slider: &layer.corner_radius,
                            origin: SettingOrigin::themed(
                                layer.theme,
                                layer.overrides.corner_radius_px,
                                layer.theme_look.frame.corner_radius_px,
                            ),
                        }
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::BlurBackground.into(),
            Box::new(
                SettingSwitch::<Group>::new(
                    LayerIndicatorKey::BlurBackground.title(),
                    |_position| Phosphor::Snowflake(Weight::Regular),
                    SwitchPresses {
                        turning_on: "frost the background behind this layer",
                        turning_off: "stop blurring behind this layer",
                    },
                    |input| {
                        let layer = shown_layer::<Group>(input);
                        SwitchReading::themed(
                            layer.theme,
                            layer.overrides.backdrop_blur,
                            layer.theme_look.backdrop_blur,
                        )
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::DropShadow.into(),
            Box::new(
                SettingSwitch::<Group>::new(
                    LayerIndicatorKey::DropShadow.title(),
                    |_position| Phosphor::SelectionBackground(Weight::Regular),
                    SwitchPresses {
                        turning_on: "cast a drop shadow under this layer",
                        turning_off: "remove the drop shadow",
                    },
                    |input| {
                        let layer = shown_layer::<Group>(input);
                        SwitchReading::themed(
                            layer.theme,
                            layer.overrides.shadow_casting,
                            layer.theme_look.frame.shadow_casting,
                        )
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::ShadowSoftness.into(),
            Box::new(
                SettingSlider::<Group>::new(
                    LayerIndicatorKey::ShadowSoftness.title(),
                    &default_layer.shadow_softness,
                    |_node, input| {
                        let layer = shown_layer::<Group>(input);
                        SliderReading {
                            slider: &layer.shadow_softness,
                            origin: SettingOrigin::themed(
                                layer.theme,
                                layer.overrides.shadow_softness_px,
                                layer.theme_look.frame.shadow_softness_px,
                            ),
                        }
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::ShadowOpacity.into(),
            Box::new(
                SettingSlider::<Group>::new(
                    LayerIndicatorKey::ShadowOpacity.title(),
                    &default_layer.shadow_opacity,
                    |_node, input| {
                        let layer = shown_layer::<Group>(input);
                        SliderReading {
                            slider: &layer.shadow_opacity,
                            origin: SettingOrigin::themed(
                                layer.theme,
                                layer.overrides.shadow_opacity,
                                layer.theme_look.frame.shadow_opacity * PERCENT_PER_UNIT,
                            ),
                        }
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::Outline.into(),
            Box::new(
                SettingSwitch::<Group>::new(
                    LayerIndicatorKey::Outline.title(),
                    |_position| Phosphor::Rectangle(Weight::Regular),
                    SwitchPresses {
                        turning_on: "trace the edges facing the screen interior",
                        turning_off: "remove the edge outline",
                    },
                    |input| {
                        let layer = shown_layer::<Group>(input);
                        SwitchReading::themed(
                            layer.theme,
                            layer.overrides.outline_tracing,
                            layer.theme_look.frame.outline_tracing,
                        )
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
        (
            LayerIndicatorKey::OutlineOpacity.into(),
            Box::new(
                SettingSlider::<Group>::new(
                    LayerIndicatorKey::OutlineOpacity.title(),
                    &default_layer.outline_opacity,
                    |_node, input| {
                        let layer = shown_layer::<Group>(input);
                        SliderReading {
                            slider: &layer.outline_opacity,
                            origin: SettingOrigin::themed(
                                layer.theme,
                                layer.overrides.outline_opacity,
                                layer.theme_look.frame.outline_opacity * PERCENT_PER_UNIT,
                            ),
                        }
                    },
                )
                .resettable()
                .present_when(presence),
            ),
        ),
    ];
    BTreeMap::from(indicators)
}
