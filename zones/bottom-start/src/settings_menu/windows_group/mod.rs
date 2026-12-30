use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    io,
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{
        CompositorStyling, CompositorStylingFacts, ModifierBindSupport, StylingControl,
    },
};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
            NodeStateMessage, Presence, SectionNode, group_state_changed, indicator_state_changed,
            panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    setting_indicators::{
        SettingMessage,
        setting_slider::{SettingSlider, SliderReading},
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::window_styling_indicators::WindowStylingIndicatorKey,
    menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::{Config, severity::Severity};

use self::switch_heat_borders::SwitchHeatVisibility;
use crate::settings_menu::{SettingsInput, SettingsMenu, menu_routing::SettingsMenuMessage};

mod compositor_rules_saving;
pub mod sqlite_compositor_styling;
pub mod switch_heat_borders;
pub mod window_styling_controls;
mod window_styling_update;

use self::window_styling_controls::{WindowStylingControls, corner_radius_slider, gaps_slider};

const UNWRITTEN_RULES_TITLE: &str = "The compositor rules are not written";

#[derive(Debug, Clone)]
pub enum WindowsMessage {
    SwitchHeatLoaded(SwitchHeatVisibility),
    WindowTaggingProbed(CompositorFeatureSupport),
    ModifierBindSupportProbed(ModifierBindSupport),
    StylingLoaded(CompositorStyling),
    RulesRendered(Result<String, String>),
    RulesWritten(Result<(), io::ErrorKind>),
    Indicator(KeyedChildEvent<WindowStylingIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

fn compositor_glyph(facts: CompositorStylingFacts) -> IconGlyph {
    match facts.display_name {
        "niri" => SimpleIcon::niri.into(),
        "sway" => SimpleIcon::Sway.into(),
        "Hyprland" => SimpleIcon::Hyprland.into(),
        _ => Phosphor::AppWindow(Weight::Regular).into(),
    }
}

fn unwritten_rules<Indicator>() -> SectionNode<Indicator>
where
    Indicator: for<'parent> PanelNode<ChildInput<'parent> = &'parent WindowStylingControls>,
{
    SectionNode {
        title: UNWRITTEN_RULES_TITLE,
        presence: |_node, input| match input.rules_file.unwritable() {
            Some(_unwritable) => Presence::Listed,
            None => Presence::Unlisted,
        },
        draw: |_node, input, _config, _clock| {
            Section::shell_table(
                UNWRITTEN_RULES_TITLE,
                dictionary_table(input.rules_file.unwritable().into_iter().map(|unwritable| {
                    LabeledValue::new(
                        ValueCell::Path(unwritable.path.to_path_buf()),
                        unwritable.kind.to_string(),
                    )
                    .level(Severity::Critical)
                })),
            )
        },
    }
}

pub struct WindowsGroup {
    pub indicators: BTreeMap<WindowStylingIndicatorKey, Box<dyn IndicatorNode<WindowsGroup>>>,
    pub state: GroupState,
}

impl Default for WindowsGroup {
    fn default() -> Self {
        let state = GroupState::default();
        let indicators = {
            let indicators: [(
                WindowStylingIndicatorKey,
                Box<dyn IndicatorNode<WindowsGroup>>,
            ); 4] = [
                (
                    WindowStylingIndicatorKey::CornerRadius,
                    Box::new(
                        SettingSlider::<WindowsGroup>::new(
                            WindowStylingIndicatorKey::CornerRadius.title(),
                            &corner_radius_slider(),
                            |_node, input| SliderReading::from(&input.corner_radius),
                        )
                        .failing(unwritten_rules())
                        .present_when(|input| {
                            input.control_presence(StylingControl::WindowCornerRadius)
                        }),
                    ),
                ),
                (
                    WindowStylingIndicatorKey::Gaps,
                    Box::new(
                        SettingSlider::<WindowsGroup>::new(
                            WindowStylingIndicatorKey::Gaps.title(),
                            &gaps_slider(),
                            |_node, input| SliderReading::from(&input.gaps),
                        )
                        .failing(unwritten_rules())
                        .present_when(|input| input.control_presence(StylingControl::WindowGaps)),
                    ),
                ),
                (
                    WindowStylingIndicatorKey::Xray,
                    Box::new(
                        SettingSwitch::<WindowsGroup>::new(
                            WindowStylingIndicatorKey::Xray.title(),
                            |_position| Phosphor::Eye(Weight::Regular),
                            SwitchPresses {
                                turning_on: "blur only the wallpaper, hiding windows behind the \
                                             shell",
                                turning_off: "blur the windows behind the shell too",
                            },
                            |input| SwitchReading::from(SwitchPosition::from(input.blur_depth)),
                        )
                        .failing(unwritten_rules())
                        .present_when(|input| {
                            input.control_presence(StylingControl::ShellBlurDepth)
                        }),
                    ),
                ),
                (
                    WindowStylingIndicatorKey::SwitchHeat,
                    Box::new(
                        SettingSwitch::<WindowsGroup>::new(
                            WindowStylingIndicatorKey::SwitchHeat.title(),
                            |_position| Phosphor::Fire(Weight::Regular),
                            SwitchPresses {
                                turning_on: "tint each window's border warmer the more often you \
                                             return to it, and ring the focused window",
                                turning_off: "keep the compositor's own borders and focus ring",
                            },
                            |input| {
                                SwitchReading::from(SwitchPosition::from(
                                    input.switch_heat.heat_visibility,
                                ))
                            },
                        )
                        .failing(unwritten_rules())
                        .present_when(|input| {
                            input.control_presence(StylingControl::SwitchHeatBorders)
                        }),
                    ),
                ),
            ];
            BTreeMap::from(indicators)
        };
        Self { indicators, state }
    }
}

impl From<KeyedChildEvent<WindowStylingIndicatorKey, SettingMessage>> for WindowsMessage {
    fn from(event: KeyedChildEvent<WindowStylingIndicatorKey, SettingMessage>) -> Self {
        WindowsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WindowsMessage {
    fn from(message: NodeStateMessage) -> Self {
        WindowsMessage::State(message)
    }
}

impl Index<WindowStylingIndicatorKey> for WindowsGroup {
    type Output = dyn IndicatorNode<WindowsGroup>;

    fn index(&self, key: WindowStylingIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for WindowsGroup {
    type ChildKey = WindowStylingIndicatorKey;
    type Child = dyn IndicatorNode<WindowsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent WindowStylingControls;
    type Message = WindowsMessage;

    fn child_keys(&self) -> impl Iterator<Item = WindowStylingIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for WindowsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Windows.title())
    }
}

impl GroupNode for WindowsGroup {
    type Parent = SettingsMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(
        &'node self,
        input: SettingsInput<'node>,
    ) -> &'node WindowStylingControls {
        &input.parent_state.shell_settings.windows
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::AppWindow(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: SettingsInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: compositor_glyph(input.parent_state.shell_settings.windows.rules_file.facts)
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: SettingsInput<'_>,
        _config: &Config,
    ) -> Subscription<WindowsMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SettingsGroupKey,
        message: WindowsMessage,
        _input: SettingsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<WindowsMessage> {
        match message {
            WindowsMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            WindowsMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            _ => NodeAction::None,
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }
}

impl From<KeyedGroupMessage<SettingsGroupKey, WindowsMessage>> for SettingsMenuMessage {
    fn from(keyed: KeyedGroupMessage<SettingsGroupKey, WindowsMessage>) -> Self {
        SettingsMenuMessage::Windows(keyed.message)
    }
}

impl TryFrom<SettingsMenuMessage> for WindowsMessage {
    type Error = SettingsMenuMessage;

    fn try_from(message: SettingsMenuMessage) -> Result<Self, SettingsMenuMessage> {
        match message {
            SettingsMenuMessage::Windows(message) => Ok(message),
            other => Err(other),
        }
    }
}
