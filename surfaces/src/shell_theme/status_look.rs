use corredo::{
    engagement::Engagement,
    theming::{danger_color, secondary_text_color, success_color, text_color, warning_color},
};
use iced::{Color, Theme, widget::text};
use sottomano_system_readings::{
    container_run_state::ContainerRunState,
    media_playback_audio::mpris_players::{LoopMode, QueueOrder},
    network_connectivity::{network_manager_proxies::LinkPhase, tailscale_status::ExitNodeOffer},
};
use sottomano_toml_config::severity::Severity;

use crate::glyph_icons::phosphor::Weight;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Off,
    Pending,
    On,
    Engaged,
}

const RESTING_IMAGE_OPACITY: f32 = 0.6;

impl Activity {
    #[must_use]
    pub const fn weight(self) -> Weight {
        match self {
            Activity::Off => Weight::Light,
            Activity::Pending => Weight::Duotone,
            Activity::On => Weight::Regular,
            Activity::Engaged => Weight::Fill,
        }
    }

    #[must_use]
    pub const fn image_opacity(self) -> f32 {
        match self {
            Activity::Engaged => 1.0,
            Activity::Off | Activity::Pending | Activity::On => RESTING_IMAGE_OPACITY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusLook {
    pub activity: Activity,
    pub severity: Severity,
}

impl StatusLook {
    #[must_use]
    pub const fn weight(self) -> Weight {
        self.activity.weight()
    }

    #[must_use]
    pub const fn engaged_as(self, engagement: Engagement) -> Self {
        match engagement {
            Engagement::AtRest => self,
            Engagement::Engaged => Self {
                activity: Activity::Engaged,
                ..self
            },
        }
    }

    #[must_use]
    pub const fn glyph_color(self) -> fn(&Theme) -> Color {
        match self.severity {
            Severity::Critical => danger_color,
            Severity::Warning => warning_color,
            Severity::Good => success_color,
            Severity::Quiet => secondary_text_color,
            Severity::Normal => match self.activity {
                Activity::Off => secondary_text_color,
                Activity::Pending => warning_color,
                Activity::On | Activity::Engaged => text_color,
            },
        }
    }

    #[must_use]
    pub const fn text_style(self) -> fn(&Theme) -> text::Style {
        match self.severity {
            Severity::Critical => text::danger,
            Severity::Warning => text::warning,
            Severity::Good => text::success,
            Severity::Quiet => text::secondary,
            Severity::Normal => match self.activity {
                Activity::Off => text::secondary,
                Activity::Pending => text::warning,
                Activity::On | Activity::Engaged => text::base,
            },
        }
    }
}

impl From<LinkPhase> for StatusLook {
    fn from(link_state: LinkPhase) -> Self {
        match link_state {
            LinkPhase::Up => StatusLook {
                activity: Activity::On,
                severity: Severity::Normal,
            },
            LinkPhase::Switching => StatusLook {
                activity: Activity::Pending,
                severity: Severity::Normal,
            },
            LinkPhase::Down => StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
        }
    }
}

impl From<ContainerRunState> for StatusLook {
    fn from(run_state: ContainerRunState) -> Self {
        match run_state {
            ContainerRunState::Running => StatusLook {
                activity: Activity::On,
                severity: Severity::Normal,
            },
            ContainerRunState::Stopped => StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
        }
    }
}

impl From<ExitNodeOffer> for StatusLook {
    fn from(exit_offer: ExitNodeOffer) -> Self {
        match exit_offer {
            ExitNodeOffer::NotOffered => StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
            ExitNodeOffer::AwaitingApproval => StatusLook {
                activity: Activity::Pending,
                severity: Severity::Normal,
            },
            ExitNodeOffer::Approved => StatusLook {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        }
    }
}

impl From<QueueOrder> for StatusLook {
    fn from(queue_order: QueueOrder) -> Self {
        match queue_order {
            QueueOrder::Shuffled => StatusLook {
                activity: Activity::On,
                severity: Severity::Normal,
            },
            QueueOrder::InOrder => StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
        }
    }
}

impl From<LoopMode> for StatusLook {
    fn from(loop_mode: LoopMode) -> Self {
        match loop_mode {
            LoopMode::Off => StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal,
            },
            LoopMode::Track | LoopMode::Playlist => StatusLook {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use sottomano_toml_config::theme::palette::Palette;

    use super::*;
    use crate::shell_theme::configured_theme::configured_theme;

    #[test]
    fn raised_severities_colour_any_activity() {
        let theme = configured_theme(&Palette::default());
        assert_eq!(
            StatusLook {
                activity: Activity::On,
                severity: Severity::Warning
            }
            .glyph_color()(&theme),
            warning_color(&theme)
        );
        assert_eq!(
            StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical
            }
            .glyph_color()(&theme),
            danger_color(&theme)
        );
        assert_eq!(
            StatusLook {
                activity: Activity::Pending,
                severity: Severity::Good
            }
            .glyph_color()(&theme),
            success_color(&theme)
        );
        assert_eq!(
            StatusLook {
                activity: Activity::On,
                severity: Severity::Quiet
            }
            .glyph_color()(&theme),
            secondary_text_color(&theme)
        );
    }

    #[test]
    fn normal_severity_colours_by_activity() {
        let theme = configured_theme(&Palette::default());
        assert_eq!(
            StatusLook {
                activity: Activity::Off,
                severity: Severity::Normal
            }
            .glyph_color()(&theme),
            secondary_text_color(&theme)
        );
        assert_eq!(
            StatusLook {
                activity: Activity::Pending,
                severity: Severity::Normal
            }
            .glyph_color()(&theme),
            warning_color(&theme)
        );
        assert_eq!(
            StatusLook {
                activity: Activity::On,
                severity: Severity::Normal
            }
            .glyph_color()(&theme),
            text_color(&theme)
        );
    }

    #[test]
    fn each_state_text_style_uses_its_colour() {
        let theme = configured_theme(&Palette::default());
        [
            Activity::Off,
            Activity::Pending,
            Activity::On,
            Activity::Engaged,
        ]
        .into_iter()
        .flat_map(|activity| {
            [
                Severity::Quiet,
                Severity::Normal,
                Severity::Good,
                Severity::Warning,
                Severity::Critical,
            ]
            .map(|severity| StatusLook { activity, severity })
        })
        .for_each(|state| {
            assert_eq!(
                (state.text_style())(&theme).color,
                Some(state.glyph_color()(&theme)),
                "{state:?}"
            );
        });
    }

    #[test]
    fn activities_keep_their_own_weight() {
        assert_eq!(
            StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical
            }
            .weight(),
            Weight::Light
        );
        assert_eq!(
            StatusLook {
                activity: Activity::Pending,
                severity: Severity::Normal
            }
            .weight(),
            Weight::Duotone
        );
        assert_eq!(
            StatusLook {
                activity: Activity::On,
                severity: Severity::Warning
            }
            .weight(),
            Weight::Regular
        );
        assert_eq!(
            StatusLook {
                activity: Activity::On,
                severity: Severity::Critical
            }
            .weight(),
            Weight::Regular
        );
    }
    #[test]
    fn engaged_fills_and_keeps_a_raised_colour() {
        let theme = configured_theme(&Palette::default());
        let engaged_warning = StatusLook {
            activity: Activity::Engaged,
            severity: Severity::Warning,
        };
        assert_eq!(engaged_warning.weight(), Weight::Fill);
        assert_eq!(engaged_warning.glyph_color()(&theme), warning_color(&theme));
        assert_eq!(
            StatusLook {
                activity: Activity::Engaged,
                severity: Severity::Normal
            }
            .glyph_color()(&theme),
            text_color(&theme)
        );
    }

    #[test]
    fn only_engaged_images_draw_fully_opaque() {
        assert!(Activity::Engaged.image_opacity() > Activity::On.image_opacity());
    }
}
