use corredo::transitions::MotionState;
use iced::{
    Animation, Rectangle, Subscription,
    animation::{Easing, Float},
    event::listen_with,
    futures::{Stream, StreamExt, stream},
    mouse,
    time::{Duration, Instant},
};
use sottomano_compositor_model::{
    compositor_ids::WindowId, compositor_window_facts::TileViewPosition,
    compositor_window_state::CompositorWindowState,
};
use sottomano_system_readings::{
    desktop_windows_apps::window_edge_placement::{FocusedWindow, Placement},
    login_session_presence::wayland_idle_notify::{IdleEdge, input_idle_edges},
};
use sottomano_toml_config::overlay_surfaces::OverlaySurfacesConfig;
use tokio::time::sleep_until;

const POINTER_SETTLE_IDLE_DELAYS: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum CardBackgroundFade {
    #[default]
    Resting,
    Fading {
        focused_window: Rectangle,
        fade_level: f32,
    },
}

impl CardBackgroundFade {
    #[must_use]
    pub fn fade_level_over(self, card_bounds: Rectangle) -> f32 {
        match self {
            Self::Fading {
                focused_window,
                fade_level,
            } if card_bounds.intersects(&focused_window) => fade_level,
            Self::Fading { .. } | Self::Resting => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum TypingSignal {
    InputEdge(IdleEdge),
    ShellPointerMoved,
    RecheckDue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardVisibility {
    Shown,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BackgroundFade {
    Unfaded,
    Faded,
}

impl Float for BackgroundFade {
    fn float_value(&self) -> f32 {
        match self {
            Self::Unfaded => 0.0,
            Self::Faded => 1.0,
        }
    }
}

pub struct TypingUnderCards {
    last_input_edge: IdleEdge,
    last_shell_pointer_motion: Instant,
    background_fading: Animation<BackgroundFade>,
}

fn fading_animation(fade: BackgroundFade, fade_duration: Duration) -> Animation<BackgroundFade> {
    Animation::new(fade)
        .easing(Easing::EaseOutCubic)
        .duration(fade_duration)
}

fn input_edge_signals(idle_delay: &Duration) -> impl Stream<Item = TypingSignal> + Send + use<> {
    input_idle_edges(*idle_delay).map(TypingSignal::InputEdge)
}

#[must_use]
pub fn viewed_window_bounds(placement: &Placement, window_id: WindowId) -> Option<Rectangle> {
    let layout = placement.viewed_window_layout(window_id)?;
    let TileViewPosition::InView {
        horizontal,
        vertical,
    } = layout.tile_position_in_view
    else {
        return None;
    };
    let (horizontal_offset, vertical_offset) = layout.window_offset_in_tile;
    let (width, height) = layout.window_size;
    Some(Rectangle {
        x: (horizontal + horizontal_offset) as f32,
        y: (vertical + vertical_offset) as f32,
        width: width as f32,
        height: height as f32,
    })
}

fn focused_window_bounds_on(output: &str, placement: &Placement) -> Option<Rectangle> {
    let FocusedWindow::Window(window_id) = placement.focused_window else {
        return None;
    };
    let workspace_id = placement.workspace_of_window(window_id)?;
    (placement.output_of_workspace(workspace_id)? == output)
        .then(|| viewed_window_bounds(placement, window_id))
        .flatten()
}

impl TypingUnderCards {
    #[must_use]
    pub fn new(now: Instant, overlay_surfaces: &OverlaySurfacesConfig) -> Self {
        Self {
            last_input_edge: IdleEdge::Idled,
            last_shell_pointer_motion: now,
            background_fading: fading_animation(
                BackgroundFade::Unfaded,
                overlay_surfaces.surface_morph_duration,
            ),
        }
    }

    pub fn adopt_config(&mut self, overlay_surfaces: &OverlaySurfacesConfig) {
        self.background_fading = fading_animation(
            self.background_fading.value(),
            overlay_surfaces.surface_morph_duration,
        );
    }

    pub fn update(
        &mut self,
        signal: TypingSignal,
        now: Instant,
        overlay_surfaces: &OverlaySurfacesConfig,
    ) {
        match signal {
            TypingSignal::InputEdge(edge) => self.last_input_edge = edge,
            TypingSignal::ShellPointerMoved => self.last_shell_pointer_motion = now,
            TypingSignal::RecheckDue => {}
        }
        let background_fade = if self.last_input_edge == IdleEdge::Resumed
            && self.pointer_settled_at(overlay_surfaces.typing_idle_delay) <= now
        {
            BackgroundFade::Faded
        } else {
            BackgroundFade::Unfaded
        };
        self.background_fading.go_mut(background_fade, now);
    }

    pub fn subscription(
        &self,
        card_visibility: CardVisibility,
        overlay_surfaces: &OverlaySurfacesConfig,
    ) -> Subscription<TypingSignal> {
        let input_edges =
            Subscription::run_with(overlay_surfaces.typing_idle_delay, input_edge_signals);
        if card_visibility == CardVisibility::Hidden {
            return input_edges;
        }
        let pointer_motion = listen_with(|event, _status, _window| match event {
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                Some(TypingSignal::ShellPointerMoved)
            }
            _ => None,
        });
        let recheck = self
            .next_recheck(overlay_surfaces.typing_idle_delay)
            .map_or_else(Subscription::none, |deadline| {
                Subscription::run_with(deadline, |&deadline| {
                    stream::once(sleep_until(deadline.into())).map(|()| TypingSignal::RecheckDue)
                })
            });
        Subscription::batch([input_edges, pointer_motion, recheck])
    }

    fn pointer_settled_at(&self, idle_delay: Duration) -> Instant {
        self.last_shell_pointer_motion + idle_delay * POINTER_SETTLE_IDLE_DELAYS
    }

    fn next_recheck(&self, idle_delay: Duration) -> Option<Instant> {
        (self.last_input_edge == IdleEdge::Resumed
            && self.background_fading.value() == BackgroundFade::Unfaded)
            .then(|| self.pointer_settled_at(idle_delay))
    }

    #[must_use]
    pub fn background_motion(&self, now: Instant) -> MotionState {
        if self.background_fading.is_animating(now) {
            MotionState::Moving
        } else {
            MotionState::Settled
        }
    }

    fn fade_level(&self, now: Instant, overlay_surfaces: &OverlaySurfacesConfig) -> f32 {
        let kept_opacity = overlay_surfaces.typing_background_opacity.clamp(0.0, 1.0);
        self.background_fading.interpolate_with(
            |background_fade| match background_fade {
                BackgroundFade::Unfaded => 0.0,
                BackgroundFade::Faded => 1.0 - kept_opacity,
            },
            now,
        )
    }

    #[must_use]
    pub fn background_fade_on(
        &self,
        output: &str,
        compositor: &CompositorWindowState,
        now: Instant,
        overlay_surfaces: &OverlaySurfacesConfig,
    ) -> CardBackgroundFade {
        let fade_level = self.fade_level(now, overlay_surfaces);
        if fade_level <= 0.0 {
            return CardBackgroundFade::Resting;
        }
        focused_window_bounds_on(output, &Placement::derive(compositor)).map_or(
            CardBackgroundFade::Resting,
            |focused_window| CardBackgroundFade::Fading {
                focused_window,
                fade_level,
            },
        )
    }
}
