use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::{ToggleControl, ToggleMessage, ToggleableSource},
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::{solar_switch_schedule::ColorMode, umbra_dark_mode::DarkModeSource},
};
use sottomano_toml_config::Config;

const MODE_RESOLUTION_NOTE: &str = "Dark or light mode picks the colour palette from the config \
                                    file and the dark or light look of the selected theme.";

pub struct ColorModeSwitch {
    pub mode_toggle: ToggleControl<DarkModeSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ColorModeSwitchMessage {
    Toggle(ToggleMessage<DarkModeSource>),
    Pressed,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ColorModeSwitchMessage {
    fn from(message: NodeStateMessage) -> Self {
        ColorModeSwitchMessage::State(message)
    }
}

impl ColorModeSwitch {
    fn icon_view<'node>(&self, config: &Config) -> Element<'node, ColorModeSwitchMessage> {
        let glyph = match self.mode_toggle.sample.get().map(|mode| mode.color_mode) {
            Some(ColorMode::Light) => Phosphor::Sun(Weight::Regular),
            Some(ColorMode::Dark) | None => Phosphor::Moon(Weight::Regular),
        };
        IconGlyph::from(glyph).view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for ColorModeSwitch {
    type Message = ColorModeSwitchMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ColorModeSwitchMessage> {
        let gestures = self.gestures(config, ());
        let value: Element<'node, ColorModeSwitchMessage> =
            NodeValue::from(&self.mode_toggle.sample)
                .view(config, |_| gestures.power_glyph().view(config));
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(value)
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![self.icon_view(config), value]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value,
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ColorModeSwitchMessage> {
        let Some(mode) = self.mode_toggle.sample.get() else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed(DarkModeSource::press_action_text(mode)),
                response: GestureResponse::Switches {
                    position: DarkModeSource::switch_position(mode),
                    message: ColorModeSwitchMessage::Pressed,
                },
            }],
        }
    }

    fn update(
        &mut self,
        message: ColorModeSwitchMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ColorModeSwitchMessage> {
        match message {
            ColorModeSwitchMessage::Toggle(toggle_message) => self
                .mode_toggle
                .update(toggle_message, clock)
                .map(ColorModeSwitchMessage::Toggle)
                .into(),
            ColorModeSwitchMessage::Pressed => self
                .mode_toggle
                .press(&DarkModeSource)
                .map(ColorModeSwitchMessage::Toggle)
                .into(),
            ColorModeSwitchMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ColorModeSwitchMessage> {
        source_subscription(DarkModeSource)
            .map(|delivery| ColorModeSwitchMessage::Toggle(ToggleMessage::Sample(delivery)))
    }
}

impl CardedNode for ColorModeSwitch {
    fn name(&self) -> NodeName {
        NodeName::fixed(DarkModeSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            Section::from(&self.mode_toggle),
            Section::note("What the mode decides", MODE_RESOLUTION_NOTE),
        ])
    }
}
