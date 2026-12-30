use std::error::Error;

use corredo::value_controls::{
    SliderEffect, SliderGesture, SliderMessage, SourceTracking, WriteOutcome,
};
use iced::Task;
use sottomano_surfaces::notification_toasts::announced_change::LevelChangeOrigin;

use super::{
    ControlMessage, ControlWriteFailure, SliderAction, SliderControl, SliderLevelAnnouncing,
};

impl ControlMessage {
    pub fn write_level<WriteError: Error + Send + Sync + 'static>(
        label: &'static str,
        value: f32,
        write: impl Future<Output = Result<(), WriteError>> + Send + 'static,
    ) -> Task<ControlMessage> {
        let device_write = async move {
            write.await.map_err(|write_error| {
                tracing::warn!(%label, error = %write_error, "slider write failed");
                ControlWriteFailure::Rejected
            })
        };
        Task::perform(device_write, move |write_outcome| {
            ControlMessage::LevelWriteFinished {
                value,
                write_outcome,
            }
        })
    }

    pub fn persisted<StoreFailure: Error + Send + Sync + 'static>(
        value: f32,
        store_outcome: Result<(), StoreFailure>,
    ) -> ControlMessage {
        ControlMessage::Persisted {
            value,
            write_outcome: store_outcome.map_err(|store_failure| {
                tracing::warn!(error = %store_failure, "slider setting not saved");
                ControlWriteFailure::Rejected
            }),
        }
    }
}

impl SliderControl {
    #[allow(clippy::needless_pass_by_value)]
    pub fn update(&mut self, control_message: ControlMessage) -> SliderAction {
        match control_message {
            ControlMessage::Press => self.gestured(SliderGesture::Toggle),
            ControlMessage::Scroll(delta) => self.gestured(SliderGesture::Scroll(delta)),
            ControlMessage::Set(position) => self.gestured(SliderGesture::Drag(position)),
            ControlMessage::Release => self.gestured(SliderGesture::Release),
            ControlMessage::LevelWriteFinished {
                value,
                write_outcome,
            } => into_action(
                self.expanding_slider
                    .update(SliderMessage::LevelWriteFinished {
                        value,
                        outcome: slider_write_outcome(write_outcome),
                    }),
            ),
            ControlMessage::Persisted {
                value,
                write_outcome,
            } => {
                let follow_up = self
                    .expanding_slider
                    .update(SliderMessage::LevelWriteFinished {
                        value,
                        outcome: slider_write_outcome(write_outcome),
                    });
                match write_outcome {
                    Ok(()) => {
                        self.expanding_slider
                            .update(SliderMessage::SourceReported(value));
                    }
                    Err(ControlWriteFailure::Rejected) => {}
                }
                into_action(follow_up)
            }
            ControlMessage::SourceReported(reported_value) => {
                let tracking_before = self.expanding_slider.synced_value.source_tracking();
                let shown_before = self.expanding_slider.synced_value.shown_value();
                self.expanding_slider
                    .update(SliderMessage::SourceReported(reported_value));
                let moved = (self.expanding_slider.synced_value.shown_value() - shown_before).abs()
                    >= self.expanding_slider.slider_step / 2.0;
                let change_origin = match tracking_before {
                    SourceTracking::FollowingSource if moved => LevelChangeOrigin::OutsidePanel,
                    SourceTracking::FollowingSource | SourceTracking::AwaitingSource => {
                        LevelChangeOrigin::FromPanel
                    }
                };
                if let SliderLevelAnnouncing::Announcing(announcement) = &mut self.level_announcing
                {
                    announcement.device_reported(change_origin);
                }
                SliderAction::None
            }
            ControlMessage::PeakLevel(peak_level) => {
                self.peak_level = peak_level;
                SliderAction::None
            }
            ControlMessage::Activity(slider_activity) => {
                let change_origin = if slider_activity == self.slider_activity {
                    LevelChangeOrigin::FromPanel
                } else {
                    LevelChangeOrigin::OutsidePanel
                };
                self.slider_activity = slider_activity;
                if let SliderLevelAnnouncing::Announcing(announcement) = &mut self.level_announcing
                {
                    announcement.device_reported(change_origin);
                }
                SliderAction::None
            }
            ControlMessage::SecondaryPressed => SliderAction::SecondaryPressed,
        }
    }

    fn gestured(&mut self, gesture: SliderGesture) -> SliderAction {
        into_action(
            self.expanding_slider
                .update(SliderMessage::Gesture(gesture)),
        )
    }
}

impl From<SliderGesture> for ControlMessage {
    fn from(gesture: SliderGesture) -> Self {
        match gesture {
            SliderGesture::Toggle => Self::Press,
            SliderGesture::Scroll(delta) => Self::Scroll(delta),
            SliderGesture::Drag(position) => Self::Set(position),
            SliderGesture::Release => Self::Release,
            SliderGesture::SecondaryPress => Self::SecondaryPressed,
        }
    }
}

fn slider_write_outcome(write_outcome: Result<(), ControlWriteFailure>) -> WriteOutcome {
    match write_outcome {
        Ok(()) => WriteOutcome::Accepted,
        Err(_) => WriteOutcome::Rejected,
    }
}

fn into_action(slider_effect: SliderEffect) -> SliderAction {
    match slider_effect {
        SliderEffect::WriteLevel(value) => SliderAction::WriteLevel(value),
        SliderEffect::Opened => SliderAction::Opened,
        SliderEffect::SecondaryPressed => SliderAction::SecondaryPressed,
        SliderEffect::Closed | SliderEffect::Unchanged => SliderAction::None,
    }
}
