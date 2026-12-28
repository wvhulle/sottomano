use std::{
    fmt::{self, Display, Formatter},
    io,
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{
        CompositorStyling, CompositorStylingFacts, ModifierBindSupport, ShellBlurDepth,
        StylingControl,
    },
};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, NodeGestures, NodeStateMessage, Presence, SectionNode,
            panel_node::PanelNode,
        },
        slider_control::SliderControl,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::window_styling_indicators::WindowStylingIndicatorKey,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::{Config, severity::Severity};

use self::switch_heat_borders::{SwitchHeatBorders, SwitchHeatVisibility};

mod compositor_rules_saving;
pub mod sqlite_compositor_styling;
pub mod switch_heat_borders;
mod window_styling_update;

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

pub struct WindowStylingControls {
    pub rules_file: CompositorRulesFile,
    pub blur_depth: ShellBlurDepth,
    pub corner_radius: SliderControl,
    pub gaps: SliderControl,
    pub switch_heat: SwitchHeatBorders,
    pub window_tagging: CompositorFeatureSupport,
}

impl WindowStylingControls {
    fn control_support(&self, control: StylingControl) -> CompositorFeatureSupport {
        match (
            control,
            self.rules_file.facts.control_support.support(control),
        ) {
            (StylingControl::SwitchHeatBorders, CompositorFeatureSupport::Available) => {
                self.window_tagging
            }
            (_, styling_support) => styling_support,
        }
    }

    fn control_presence(&self, control: StylingControl) -> Presence {
        match self.control_support(control) {
            CompositorFeatureSupport::Available => Presence::Listed,
            CompositorFeatureSupport::Missing => Presence::Unlisted,
        }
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
    pub styling_controls: WindowStylingControls,
    pub indicators: ChildNodes<WindowsGroup>,
    pub state: GroupState,
}

impl From<CompositorRulesFile> for WindowsGroup {
    fn from(rules_file: CompositorRulesFile) -> Self {
        let defaults = CompositorStyling::default();
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Windows));
        let indicators = ChildNodes::default()
            .quiet(
                &state,
                WindowStylingIndicatorKey::CornerRadius,
                SettingSlider::<WindowsGroup>::new(
                    WindowStylingIndicatorKey::CornerRadius.title(),
                    |_node, input| SliderReading::from(&input.corner_radius),
                )
                .failing(unwritten_rules())
                .present_when(|input| input.control_presence(StylingControl::WindowCornerRadius)),
            )
            .quiet(
                &state,
                WindowStylingIndicatorKey::Gaps,
                SettingSlider::<WindowsGroup>::new(
                    WindowStylingIndicatorKey::Gaps.title(),
                    |_node, input| SliderReading::from(&input.gaps),
                )
                .failing(unwritten_rules())
                .present_when(|input| input.control_presence(StylingControl::WindowGaps)),
            )
            .quiet(
                &state,
                WindowStylingIndicatorKey::Xray,
                SettingSwitch::<WindowsGroup>::new(
                    WindowStylingIndicatorKey::Xray.title(),
                    |_position| Phosphor::Eye(Weight::Regular),
                    SwitchPresses {
                        turning_on: "blur only the wallpaper, hiding windows behind the shell",
                        turning_off: "blur the windows behind the shell too",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.blur_depth)),
                )
                .failing(unwritten_rules())
                .present_when(|input| input.control_presence(StylingControl::ShellBlurDepth)),
            )
            .quiet(
                &state,
                WindowStylingIndicatorKey::SwitchHeat,
                SettingSwitch::<WindowsGroup>::new(
                    WindowStylingIndicatorKey::SwitchHeat.title(),
                    |_position| Phosphor::Fire(Weight::Regular),
                    SwitchPresses {
                        turning_on: "tint each window's border warmer the more often you return \
                                     to it, and ring the focused window",
                        turning_off: "keep the compositor's own borders and focus ring",
                    },
                    |input| {
                        SwitchReading::from(SwitchPosition::from(input.switch_heat.heat_visibility))
                    },
                )
                .failing(unwritten_rules())
                .present_when(|input| input.control_presence(StylingControl::SwitchHeatBorders)),
            );
        let mut windows_group = Self {
            styling_controls: WindowStylingControls {
                rules_file,
                blur_depth: defaults.blur_depth,
                corner_radius: SliderControl::new(
                    WindowStylingIndicatorKey::CornerRadius.title(),
                    0.0..=24.0,
                    Phosphor::FrameCorners(Weight::Regular),
                )
                .icon_only()
                .readout(|value, _| format!("{} px", value.round())),
                gaps: SliderControl::new(
                    WindowStylingIndicatorKey::Gaps.title(),
                    0.0..=48.0,
                    Phosphor::Columns(Weight::Regular),
                )
                .icon_only()
                .readout(|value, _| format!("{} px", value.round())),
                switch_heat: SwitchHeatBorders::default(),
                window_tagging: CompositorFeatureSupport::Missing,
            },
            indicators,
            state,
        };
        windows_group.adopt_styling(defaults);
        windows_group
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
        &self.indicators[key]
    }
}

impl PanelNode for WindowsGroup {
    type ChildKey = WindowStylingIndicatorKey;
    type Child = dyn IndicatorNode<WindowsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = &'parent WindowStylingControls;
    type Message = WindowsMessage;

    fn child_keys(&self) -> impl Iterator<Item = WindowStylingIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for WindowsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Windows.title())
    }
}

impl WindowsGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WindowsMessage>> {
        self.indicators
            .menu_rows(&self.styling_controls, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, WindowsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: compositor_glyph(self.styling_controls.rules_file.facts)
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            &self.styling_controls,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, &self.styling_controls, config, clock)
    }
}
