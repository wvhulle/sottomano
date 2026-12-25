mod expanding_slider_view;

use std::{ops::RangeInclusive, time::Duration};

use iced::{Element, mouse::ScrollDelta};

use crate::{
    press_actions::{Gesture, MouseGesture, PressAction},
    selection_scroll::wheel_step_direction,
    transitions::ExpansionState,
    value_controls::{
        SliderAccents,
        synced_value::{Nudge, SyncedValue, ValueWrite},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollWrites {
    Absolute,
    Relative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryPress {
    Ignored,
    Reported { does: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteOutcome {
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderGesture {
    Toggle,
    Scroll(ScrollDelta),
    Drag(f32),
    Release,
    SecondaryPress,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderMessage {
    Gesture(SliderGesture),
    AbsoluteWritten { value: f32, outcome: WriteOutcome },
    RelativeWritten(f32),
    RelativeFailed,
    SourceReported(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliderEffect {
    Unchanged,
    Opened,
    Closed,
    SecondaryPressed,
    Write(ValueWrite),
}

#[derive(Clone, Copy)]
pub struct SliderLook {
    pub icon_size_px: f32,
    pub stroke_width_px: f32,
    pub accents: SliderAccents,
}

type ElementPart<'view, Message> = Box<dyn Fn() -> Element<'view, Message> + 'view>;

pub struct ExpandingSliderParts<'view, Message> {
    pub collapsed: ElementPart<'view, Message>,
    pub face: ElementPart<'view, Message>,
    pub readout: ElementPart<'view, Message>,
    pub look: Box<dyn Fn() -> SliderLook + 'view>,
    pub decorate:
        Box<dyn Fn(Element<'view, Message>, ExpansionState) -> Element<'view, Message> + 'view>,
    pub gap_px: f32,
    pub expansion_duration: Duration,
}

#[derive(Debug)]
pub struct ExpandingSlider {
    pub expansion_state: ExpansionState,
    scroll_accumulated: f32,
    pub synced_value: SyncedValue,
    pub range: RangeInclusive<f32>,
    pub scroll_step: f32,
    pub slider_step: f32,
    scroll_writes: ScrollWrites,
    secondary_press: SecondaryPress,
}

impl ExpandingSlider {
    #[must_use]
    pub fn new(range: RangeInclusive<f32>) -> Self {
        Self {
            expansion_state: ExpansionState::Collapsed,
            scroll_accumulated: 0.0,
            synced_value: SyncedValue::default(),
            range,
            scroll_step: 1.0,
            slider_step: 1.0,
            scroll_writes: ScrollWrites::Absolute,
            secondary_press: SecondaryPress::Ignored,
        }
    }

    #[must_use]
    pub fn scroll_step(self, scroll_step: f32) -> Self {
        Self {
            scroll_step,
            ..self
        }
    }

    #[must_use]
    pub fn slider_step(self, slider_step: f32) -> Self {
        Self {
            slider_step,
            ..self
        }
    }

    #[must_use]
    pub fn scroll_writes(self, scroll_writes: ScrollWrites) -> Self {
        Self {
            scroll_writes,
            ..self
        }
    }

    #[must_use]
    pub fn secondary_press(self, secondary_press: SecondaryPress) -> Self {
        Self {
            secondary_press,
            ..self
        }
    }

    #[must_use]
    pub fn fraction_of_range(&self) -> f32 {
        let span = self.range.end() - self.range.start();
        ((self.synced_value.shown_value() - self.range.start()) / span).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn toggle_gesture(&self) -> Gesture<SliderGesture> {
        let does = match self.expansion_state {
            ExpansionState::Collapsed => "open the slider",
            ExpansionState::Expanded => "close the slider",
        };
        Gesture::new(MouseGesture::LeftClick, does, SliderGesture::Toggle)
    }

    #[must_use]
    pub fn scroll_gesture() -> Gesture<fn(ScrollDelta) -> SliderGesture> {
        Gesture::new(MouseGesture::Scroll, "adjust", SliderGesture::Scroll)
    }

    #[must_use]
    pub fn secondary_gestures(&self) -> Vec<Gesture<SliderGesture>> {
        match self.secondary_press {
            SecondaryPress::Reported { does } => vec![Gesture::new(
                MouseGesture::RightClick,
                does,
                SliderGesture::SecondaryPress,
            )],
            SecondaryPress::Ignored => Vec::new(),
        }
    }

    #[must_use]
    pub fn press_actions(&self) -> Vec<PressAction> {
        [
            PressAction::from(&self.toggle_gesture()),
            PressAction::from(&Self::scroll_gesture()),
        ]
        .into_iter()
        .chain(self.secondary_gestures().iter().map(PressAction::from))
        .collect()
    }

    pub fn close(&mut self) {
        self.expansion_state = ExpansionState::Collapsed;
    }

    pub fn update(&mut self, message: SliderMessage) -> SliderEffect {
        match message {
            SliderMessage::Gesture(gesture) => self.gestured(gesture),
            SliderMessage::AbsoluteWritten { value, outcome } => {
                let outcome = match outcome {
                    WriteOutcome::Accepted => Ok(()),
                    WriteOutcome::Rejected => Err(()),
                };
                self.synced_value
                    .absolute_write_finished(value, &outcome)
                    .map_or(SliderEffect::Unchanged, SliderEffect::Write)
            }
            SliderMessage::RelativeWritten(value) => self
                .synced_value
                .relative_write_resolved(value)
                .map_or(SliderEffect::Unchanged, SliderEffect::Write),
            SliderMessage::RelativeFailed => {
                self.synced_value.relative_write_failed();
                SliderEffect::Unchanged
            }
            SliderMessage::SourceReported(value) => {
                self.synced_value.source_reported(value, self.slider_step);
                SliderEffect::Unchanged
            }
        }
    }

    fn gestured(&mut self, gesture: SliderGesture) -> SliderEffect {
        match gesture {
            SliderGesture::Toggle => match self.expansion_state {
                ExpansionState::Collapsed => {
                    self.expansion_state = ExpansionState::Expanded;
                    SliderEffect::Opened
                }
                ExpansionState::Expanded => {
                    self.expansion_state = ExpansionState::Collapsed;
                    SliderEffect::Closed
                }
            },
            SliderGesture::Scroll(delta) => self.scrolled(delta),
            SliderGesture::Drag(value) => self
                .synced_value
                .drag_moved_to(value)
                .map_or(SliderEffect::Unchanged, SliderEffect::Write),
            SliderGesture::Release => self
                .synced_value
                .drag_ended(self.slider_step)
                .map_or(SliderEffect::Unchanged, SliderEffect::Write),
            SliderGesture::SecondaryPress => match self.secondary_press {
                SecondaryPress::Reported { .. } => SliderEffect::SecondaryPressed,
                SecondaryPress::Ignored => SliderEffect::Unchanged,
            },
        }
    }

    fn scrolled(&mut self, delta: ScrollDelta) -> SliderEffect {
        let Some(steps) = wheel_step_direction(&mut self.scroll_accumulated, delta) else {
            return SliderEffect::Unchanged;
        };
        let shown = self.synced_value.shown_value();
        #[expect(
            clippy::cast_precision_loss,
            reason = "a scroll gesture moves a handful of steps"
        )]
        let target =
            (shown + steps as f32 * self.scroll_step).clamp(*self.range.start(), *self.range.end());
        match self.scroll_writes {
            ScrollWrites::Absolute => self.synced_value.scrolled_to(target),
            ScrollWrites::Relative => self.synced_value.nudged_by(Nudge {
                step_delta: target - shown,
                resulting_value: target,
            }),
        }
        .map_or(SliderEffect::Unchanged, SliderEffect::Write)
    }
}
