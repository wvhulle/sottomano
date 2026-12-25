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
use sottomano_toml_config::notification_toasts::WhileTypingConfig;
use tokio::time::sleep_until;
use uom::si::{f64::Ratio, ratio::ratio};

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
pub enum BackgroundFade {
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
    pub background_fade: BackgroundFade,
}

#[must_use]
pub fn fading_animation(
    fade: BackgroundFade,
    fade_duration: Duration,
) -> Animation<BackgroundFade> {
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
    pub fn new(now: Instant) -> Self {
        Self {
            last_input_edge: IdleEdge::Idled,
            last_shell_pointer_motion: now,
            background_fade: BackgroundFade::Unfaded,
        }
    }

    pub fn update(&mut self, signal: TypingSignal, now: Instant, while_typing: &WhileTypingConfig) {
        match signal {
            TypingSignal::InputEdge(edge) => self.last_input_edge = edge,
            TypingSignal::ShellPointerMoved => self.last_shell_pointer_motion = now,
            TypingSignal::RecheckDue => {}
        }
        self.background_fade = if self.last_input_edge == IdleEdge::Resumed
            && self.pointer_settled_at(while_typing.idle_delay) <= now
        {
            BackgroundFade::Faded
        } else {
            BackgroundFade::Unfaded
        };
    }

    pub fn subscription(
        &self,
        card_visibility: CardVisibility,
        while_typing: &WhileTypingConfig,
    ) -> Subscription<TypingSignal> {
        let input_edges = Subscription::run_with(while_typing.idle_delay, input_edge_signals);
        if card_visibility == CardVisibility::Hidden {
            return input_edges;
        }
        let pointer_motion = listen_with(|event, _status, _window| match event {
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                Some(TypingSignal::ShellPointerMoved)
            }
            _ => None,
        });
        let recheck = self.next_recheck(while_typing.idle_delay).map_or_else(
            Subscription::none,
            |deadline| {
                Subscription::run_with(deadline, |&deadline| {
                    stream::once(sleep_until(deadline.into())).map(|()| TypingSignal::RecheckDue)
                })
            },
        );
        Subscription::batch([input_edges, pointer_motion, recheck])
    }

    fn pointer_settled_at(&self, idle_delay: Duration) -> Instant {
        self.last_shell_pointer_motion + idle_delay * POINTER_SETTLE_IDLE_DELAYS
    }

    fn next_recheck(&self, idle_delay: Duration) -> Option<Instant> {
        (self.last_input_edge == IdleEdge::Resumed
            && self.background_fade == BackgroundFade::Unfaded)
            .then(|| self.pointer_settled_at(idle_delay))
    }
}

#[must_use]
pub fn background_fade_on(
    output: &str,
    compositor: &CompositorWindowState,
    fading: &Animation<BackgroundFade>,
    now: Instant,
    while_typing: &WhileTypingConfig,
) -> CardBackgroundFade {
    let kept_opacity =
        (Ratio::from(while_typing.background_opacity).get::<ratio>() as f32).min(1.0);
    let fade_level = fading.interpolate_with(
        |background_fade| match background_fade {
            BackgroundFade::Unfaded => 0.0,
            BackgroundFade::Faded => 1.0 - kept_opacity,
        },
        now,
    );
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
