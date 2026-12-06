use std::{borrow::Cow, rc::Rc};

use corredo::press_actions::{Gesture, MouseGesture, PressAction};
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
    shell_theme::status_look::Activity,
};

use super::indicator::PRESSED_GESTURES;
use crate::{
    group_indicators::{
        group_events::GroupEvent,
        indicator_alert::IndicatorAlert,
        indicator_controls::{IndicatorPinning, IndicatorPowerControl, RowScroll},
        indicator_drawing::{IndicatorFace, ReadoutBadge},
        indicator_gestures::RowGesture,
        panel_node::{
            Clock, Config, DynIndicator, DynPanelNode, ErasedNode, Held, Indicator, NodeIcon,
            NodeName, NodeRefresh, Presence, Press, Refresh, Severity, StatusLook, Subscription,
            ValuePlace, ValueView,
        },
    },
    panel_menus::menu_routing::PanelMenusMessage,
};
pub struct ErasedIndicator<Node>(pub Node);

impl<'model, Node: Indicator<'model> + 'model> From<ErasedIndicator<Node>> for ErasedNode<'model> {
    fn from(indicator: ErasedIndicator<Node>) -> Self {
        ErasedNode::Indicator(Box::new(indicator))
    }
}

impl<'model, Node: Indicator<'model> + 'model> From<ErasedIndicator<Node>>
    for Box<dyn DynIndicator<'model> + 'model>
{
    fn from(indicator: ErasedIndicator<Node>) -> Self {
        Box::new(indicator)
    }
}

impl<'model, Node: Indicator<'model>> ErasedIndicator<Node> {
    fn pressed_by(
        &self,
        gesture: MouseGesture,
        config: &'model Config,
    ) -> Press<'model, Node::Interaction> {
        match self.0.reading() {
            Held::Current(reading) | Held::Stale(reading) => {
                self.0.pressed(reading, config, gesture)
            }
            Held::Absent(_) => Press::Inert,
        }
    }
}

impl<'model, Node: Indicator<'model> + 'model> DynPanelNode<'model> for ErasedIndicator<Node> {
    fn name(&self) -> NodeName {
        self.0.name()
    }

    fn icon(&self, config: &Config) -> NodeIcon {
        self.0.icon(config)
    }

    fn source(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        self.0.source(config).map(Into::into)
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        self.0
            .children(config, clock)
            .into_iter()
            .map(Into::into)
            .collect()
    }
}

impl<'model, Node: Indicator<'model> + 'model> DynIndicator<'model> for ErasedIndicator<Node> {
    fn presence(&self) -> Presence {
        match self.0.reading() {
            Held::Current(reading) | Held::Stale(reading) => self.0.listed(reading),
            Held::Absent(absence) => absence.presence,
        }
    }

    fn alert(&self, config: &'model Config, clock: Clock) -> IndicatorAlert {
        match self.0.reading() {
            Held::Current(reading) => self.0.alert(reading, config, clock),
            Held::Stale(reading) => IndicatorAlert {
                status_look: StatusLook {
                    activity: Activity::Off,
                    severity: Severity::Critical,
                },
                ..self.0.alert(reading, config, clock)
            },
            Held::Absent(absence) => {
                IndicatorAlert::new(Cow::from(&self.0.name()), absence.status_look)
            }
        }
    }

    fn face(&self, config: &'model Config, clock: Clock) -> IndicatorFace {
        IndicatorFace {
            name: Cow::from(&self.0.name()),
            icon: self.0.icon(config),
            status_look: self.alert(config, clock).status_look,
            ordinal: self.0.ordinal(),
        }
    }

    fn value_view(
        &self,
        config: &'model Config,
        place: ValuePlace,
        clock: Clock,
    ) -> ValueView<'model, GroupEvent> {
        let (Held::Current(reading) | Held::Stale(reading)) = self.0.reading() else {
            return ValueView::Empty;
        };
        let face = self.face(config, clock);
        let placed_face = match place {
            ValuePlace::Handle(engagement) => IndicatorFace {
                status_look: face.status_look.engaged_as(engagement),
                ..face
            },
            ValuePlace::PanelItem | ValuePlace::MenuRow => face,
        };
        self.0
            .value_view(reading, &placed_face, config, place, clock)
            .map(|interaction| GroupEvent::Interaction(interaction.into()))
    }

    fn badge(&self, config: &'model Config, clock: Clock) -> ReadoutBadge {
        match self.0.reading() {
            Held::Current(reading) | Held::Stale(reading) => {
                self.0.readout(reading, config, clock).badge
            }
            Held::Absent(_) => ReadoutBadge::Unbadged,
        }
    }

    fn gestures(&self, config: &'model Config) -> Vec<RowGesture> {
        PRESSED_GESTURES
            .into_iter()
            .filter_map(|gesture| match self.pressed_by(gesture, config) {
                Press::Does { does, interaction }
                | Press::Switches {
                    does, interaction, ..
                }
                | Press::Stops { does, interaction } => {
                    Some(Gesture::new(gesture, does, interaction.into()))
                }
                Press::Inert | Press::Scrolls { .. } => None,
            })
            .collect()
    }

    fn scroll(&self, config: &'model Config) -> RowScroll<'model> {
        match self.pressed_by(MouseGesture::Scroll, config) {
            Press::Scrolls { on_scroll, .. } => {
                RowScroll::AdjustsValue(Rc::new(move |delta| on_scroll(delta).into()))
            }
            Press::Inert | Press::Does { .. } | Press::Switches { .. } | Press::Stops { .. } => {
                RowScroll::Inert
            }
        }
    }

    fn power_control(&self, config: &'model Config) -> IndicatorPowerControl {
        match self.pressed_by(MouseGesture::LeftClick, config) {
            Press::Switches { position, .. } => IndicatorPowerControl::Switch(position),
            Press::Stops { .. } => IndicatorPowerControl::StopGlyph,
            Press::Inert | Press::Does { .. } | Press::Scrolls { .. } => {
                IndicatorPowerControl::Absent
            }
        }
    }

    fn press_actions(&self, config: &'model Config) -> Vec<PressAction> {
        let node_actions = self.0.press_actions();
        let scroll_action = match self.pressed_by(MouseGesture::Scroll, config) {
            Press::Scrolls { does, .. }
                if node_actions
                    .iter()
                    .all(|action| action.gesture != MouseGesture::Scroll) =>
            {
                Some(PressAction {
                    gesture: MouseGesture::Scroll,
                    does: does.into(),
                })
            }
            Press::Scrolls { .. }
            | Press::Inert
            | Press::Does { .. }
            | Press::Switches { .. }
            | Press::Stops { .. } => None,
        };
        self.gestures(config)
            .iter()
            .map(PressAction::from)
            .chain(scroll_action)
            .chain(node_actions)
            .collect()
    }

    fn default_watch(&self) -> AlertWatch {
        self.0.default_watch()
    }

    fn pinning(&self, config: &Config) -> IndicatorPinning {
        self.0.pinning(config)
    }

    fn refresh(&self, config: &Config) -> NodeRefresh {
        match self.0.refresh(config) {
            Refresh::Unrefreshable => NodeRefresh::Unrefreshable,
            Refresh::Fetch(fetch) => NodeRefresh::Fetch(fetch.map(Into::into)),
            Refresh::Interaction(interaction) => NodeRefresh::Interaction(interaction.into()),
        }
    }
}
