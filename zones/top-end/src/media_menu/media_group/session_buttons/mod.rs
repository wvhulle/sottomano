mod confirm_button;

use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{ConfirmStage, MouseGesture, PressAction},
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::player_indicators::PlayerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::media_playback_audio::mpris_players::{
    Command, CommandOffer, Status,
};
use sottomano_toml_config::{Config, severity::Severity};

use self::confirm_button::configured_confirm_button;
use super::player_group::{PlayerGroup, PlayerIndicatorMessage, PlayerInput};

const STOPPED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Normal,
};

pub struct StopButton {
    pub state: ChildState,
    pub sections: BTreeMap<StopSection, SectionNode<StopButton>>,
    pub press_states: PressStates<StopButton, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StopSection {}

impl Default for StopButton {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::new(),
            press_states: PressStates {
                current: |_node, input| match stop_offer(input) {
                    CommandOffer::Offered => PressOffer::Offered(()),
                    CommandOffer::NotOffered => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "stop playback",
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Sends(PlayerIndicatorMessage::Command(Command::Stop))
                        },
                    }],
                )]),
            },
        }
    }
}

fn stop_offer(input: PlayerInput<'_>) -> CommandOffer {
    match input.media.get() {
        Some(media) if media.status != Status::Stopped => media.capabilities.stop,
        Some(_) | None => CommandOffer::NotOffered,
    }
}

fn quit_offer(input: PlayerInput<'_>) -> CommandOffer {
    match input.media.get() {
        Some(media) => media.capabilities.quit,
        None => CommandOffer::NotOffered,
    }
}

impl Display for StopButton {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PlayerIndicatorKey::Stop.fmt(formatter)
    }
}

impl Index<StopSection> for StopButton {
    type Output = SectionNode<StopButton>;

    fn index(&self, section: StopSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for StopButton {
    type ChildKey = StopSection;
    type Child = SectionNode<StopButton>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = PlayerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = StopSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PlayerGroup> for StopButton {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PlayerInput<'_>, _clock: Clock) -> Presence {
        match stop_offer(input) {
            CommandOffer::Offered => Presence::Listed,
            CommandOffer::NotOffered => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Stop(Activity::Off.weight()).into()
    }

    fn icon<'node>(
        &'node self,
        _input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PlayerIndicatorMessage> {
        status_glyph(
            IconGlyph::from(Phosphor::Stop(Activity::Off.weight())),
            STOPPED_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn gestures<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, PlayerIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuitPress {
    Quit,
    Confirm,
}

pub struct QuitButton {
    pub state: ChildState,
    pub sections: BTreeMap<QuitSection, SectionNode<QuitButton>>,
    pub press_states: PressStates<QuitButton, QuitPress>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuitSection {}

impl Default for QuitButton {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::new(),
            press_states: PressStates {
                current: |_node, input| match quit_offer(input) {
                    CommandOffer::Offered => {
                        PressOffer::Offered(match input.readings.quit_button.stage {
                            ConfirmStage::Idle => QuitPress::Quit,
                            ConfirmStage::Armed => QuitPress::Confirm,
                        })
                    }
                    CommandOffer::NotOffered => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([
                    (
                        QuitPress::Quit,
                        vec![PressNode {
                            gesture: MouseGesture::LeftClick,
                            does: "quit the player",
                            respond: |_node, _stage, _input, _config| {
                                GestureResponse::Sends(PlayerIndicatorMessage::Quit)
                            },
                        }],
                    ),
                    (
                        QuitPress::Confirm,
                        vec![PressNode {
                            gesture: MouseGesture::LeftClick,
                            does: "confirm quitting the player",
                            respond: |_node, _stage, _input, _config| {
                                GestureResponse::Sends(PlayerIndicatorMessage::Quit)
                            },
                        }],
                    ),
                ]),
            },
        }
    }
}

impl Display for QuitButton {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PlayerIndicatorKey::Quit.fmt(formatter)
    }
}

impl Index<QuitSection> for QuitButton {
    type Output = SectionNode<QuitButton>;

    fn index(&self, section: QuitSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for QuitButton {
    type ChildKey = QuitSection;
    type Child = SectionNode<QuitButton>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PlayerInput<'parent>;
    type Message = PlayerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = QuitSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PlayerGroup> for QuitButton {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PlayerInput<'_>, _clock: Clock) -> Presence {
        match quit_offer(input) {
            CommandOffer::Offered => Presence::Listed,
            CommandOffer::NotOffered => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Power(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: PlayerInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, PlayerIndicatorMessage> {
        Space::new().into()
    }
    fn value<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, PlayerIndicatorMessage> {
        ControlledValue::Uncontrolled(configured_confirm_button(
            &input.readings.quit_button,
            config,
            self.node_glyph(),
            PlayerIndicatorMessage::Quit,
            PlayerIndicatorMessage::CancelQuit,
        ))
    }

    fn gestures<'node>(
        &'node self,
        input: PlayerInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, PlayerIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
