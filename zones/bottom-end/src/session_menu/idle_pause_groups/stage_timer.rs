use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            ChildState, GestureResponse, IndicatorNode, NodeGestures, PressStates, SectionNode,
            panel_node::PanelNode,
            press_states::{PressNode, PressOffer},
        },
        slider_control::{ControlMessage, SliderActivity, SliderShownIndicator},
    },
    setting_indicators::SettingMessage,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    indicator_keys::idle_pause_indicators::IdlePauseIndicatorKey,
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::login_session_presence::idle_session_actions::IdleAction;
use sottomano_toml_config::Config;

use super::{
    IdleChainState, IdlePauseGroups,
    pause_group_elements::stage_slider_glyph,
    stage_sections::{StageSection, stage_sections},
};

pub struct StageTimer {
    pub state: ChildState,
    pub stage: IdleAction,
    pub sections: BTreeMap<StageSection, SectionNode<StageTimer>>,
    pub press_states: PressStates<StageTimer, ()>,
}

impl From<IdleAction> for StageTimer {
    fn from(stage: IdleAction) -> Self {
        Self {
            state: ChildState::default(),
            stage,
            sections: stage_sections(stage),
            press_states: PressStates {
                current: |_node: &StageTimer, _input| PressOffer::Offered(()),
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::Scroll,
                        does: "change the value",
                        respond: |_node: &StageTimer, (), _input, _config| {
                            GestureResponse::Scrolls(Rc::new(|delta| {
                                SettingMessage::Controlled(ControlMessage::Scroll(delta))
                            }))
                        },
                    }],
                )]),
            },
        }
    }
}

impl From<&StageTimer> for IdleAction {
    fn from(stage_timer: &StageTimer) -> Self {
        stage_timer.stage
    }
}

impl Display for StageTimer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        IdlePauseIndicatorKey::from(self.stage).fmt(formatter)
    }
}

impl Index<StageSection> for StageTimer {
    type Output = SectionNode<StageTimer>;

    fn index(&self, section: StageSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for StageTimer {
    type ChildKey = StageSection;
    type Child = SectionNode<StageTimer>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent IdleChainState;
    type Message = SettingMessage;

    fn child_keys(&self) -> impl Iterator<Item = StageSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<IdlePauseGroups> for StageTimer {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        stage_slider_glyph(self.stage)(0.0, SliderActivity::Inactive).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        let control = &input.pauses[self.stage].timer.control;
        status_glyph(
            control.effective_icon(),
            input.stage_look(self.stage, control.shown_status_look(config)),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SettingMessage> {
        let control = &input.pauses[self.stage].timer.control;
        ControlledValue::Uncontrolled(control.menu_view(config).map(SettingMessage::Controlled))
    }

    fn pinned_view<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SettingMessage> {
        let control = &input.pauses[self.stage].timer.control;
        control
            .view(
                config,
                SliderShownIndicator {
                    face: control.indicator_face(config),
                    readout: control.indicator_readout(config.calendar.locale),
                },
            )
            .map(SettingMessage::Controlled)
    }

    fn gestures<'node>(
        &'node self,
        input: &'node IdleChainState,
        config: &'node Config,
    ) -> NodeGestures<'node, SettingMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
