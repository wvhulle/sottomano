use std::{
    borrow::Cow,
    iter,
    time::{Duration, Instant},
};

use corredo::theming::text_color;
use iced::{
    Color, Element, Length, Padding, Rectangle, Settings, Subscription, Task, Theme,
    advanced::widget::operate,
    alignment::Vertical,
    executor,
    theme::Style,
    time::every,
    widget::{container, stack},
    window,
};
use iced_controller_diagram::ControllerArtwork;
use iced_exwlshell::SurfaceRegionsCollector;
use iced_test::program::{Preset, Program};
use sottomano_panel_nodes::{
    appearance_presets::ShellAppearance,
    group_menus::group_menu_state::{GroupMenuMessage, NodeStates},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::HoverCardHost,
    icon_catalog::{drawable_icon_catalog::IconCatalog, favicons::Favicons},
    indicator_group_identity::IndicatorGroupIdentity,
    notification_toasts::{
        NotificationLayer,
        toast_messages::{NotificationMessage, ToastPreferenceMessage},
        toast_preferences::AlertSound,
    },
    shell_theme::{
        configured_theme::configured_theme,
        themed_text::{point_generic_font_families_at, resolved_font_faces},
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    screen_brightness_color::solar_switch_schedule::ColorMode,
};
use sottomano_toml_config::{Config, Palette, screen_edges::Position};

use crate::{
    backdrop_photo::BackdropPhotos,
    fixtures::{sample, showcase_epoch},
    frosted_backdrop::{FrostedBackdrop, frosted_blur_rectangles},
    scenes::{CANVAS, GroupShown, SCENES, Scene, SceneBackdrop},
    scripted_frames::scripted_frames,
    scripted_session::FRAME_INTERVAL,
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
    showcased_group::{ShowcasedGroup, recorded_look},
};

mod showcase_hover_cards;
mod showcase_interactions;
mod showcase_surfaces;
mod showcase_window_menu_bar;

pub(crate) const SHOWCASE_FLOAT_OFFSET_PX: f32 = 0.0;
pub(crate) const HOVER_FETCH_LATENCY: Duration = Duration::from_millis(700);
pub(crate) const PRESS_REPLY_LATENCY: Duration = Duration::from_millis(500);

#[must_use]
pub fn booting_clock() -> Clock {
    Clock {
        wall: showcase_epoch(),
        ..Clock::real()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Pacing {
    Realtime,
    Scripted,
}

pub struct ShowcaseProgram {
    config: Config,
    presets: Vec<Preset<ShowcaseState, ShowcaseMessage>>,
    pacing: Pacing,
    start: Clock,
    backdrop_photos: BackdropPhotos,
}

impl ShowcaseProgram {
    #[must_use]
    pub fn interactive(config: &Config) -> Self {
        Self::with_pacing(config, Pacing::Realtime, booting_clock())
    }

    #[must_use]
    pub fn scripted(config: &Config, start: Clock) -> Self {
        Self::with_pacing(config, Pacing::Scripted, start)
    }

    fn with_pacing(config: &Config, pacing: Pacing, start: Clock) -> Self {
        let mut config = config.clone();
        config.theme.light_palette = Palette::light();
        let config = &config;
        let backdrop_photos = BackdropPhotos::decoded();
        let presets = SCENES
            .iter()
            .map(|scene| {
                let config = config.clone();
                let backdrop_photos = backdrop_photos.clone();
                Preset::new(scene.name, move || {
                    ShowcaseState::boot(scene, &config, &backdrop_photos, start)
                })
            })
            .collect();
        ShowcaseProgram {
            config: config.clone(),
            presets,
            pacing,
            start,
            backdrop_photos,
        }
    }

    pub(crate) fn preset(&self, scene: &Scene) -> &Preset<ShowcaseState, ShowcaseMessage> {
        self.presets
            .iter()
            .find(|preset| preset.name() == scene.name)
            .expect("every scene has a preset")
    }
}

pub struct ShowcaseState {
    scene: &'static Scene,
    config: Config,
    appearance: ShellAppearance,
    icon_catalog: IconCatalog,
    desktop_entries: DesktopEntries,
    favicons: Favicons,
    controller_artwork: ControllerArtwork,
    group: ShowcasedGroup,
    group_menus: NodeStates,
    hover_card: HoverCardHost,
    notifications: NotificationLayer<ShowcaseInteraction>,
    clock: Clock,
    booted_at: Clock,
    delivered_sample: u32,
    pending_hover_replies: Vec<PendingFixtureReply>,
    pending_press_replies: Vec<PendingFixtureReply>,
    backdrop_photos: BackdropPhotos,
    frosted_rows: Vec<Rectangle>,
}

struct PendingFixtureReply {
    due: Instant,
    reply: ShowcaseMessage,
}

impl ShowcaseState {
    fn boot(
        scene: &'static Scene,
        config: &Config,
        backdrop_photos: &BackdropPhotos,
        clock: Clock,
    ) -> (Self, Task<ShowcaseMessage>) {
        let appearance = recorded_look();
        let mut config = config.clone();
        config.theme.palette = scheme_palette(&config, appearance.scheme);
        let config = &config;
        point_generic_font_families_at(&config.theme);
        let hover_card = HoverCardHost::default();
        let mut group = (scene.group)(config, clock);
        let pinned_groups = match &scene.shown {
            GroupShown::OnPanel => group
                .shown_families()
                .into_iter()
                .map(IndicatorGroupIdentity::sole)
                .collect(),
            GroupShown::PinnedFrom {
                group: pinned_group,
                ..
            } => vec![pinned_group.clone()],
            GroupShown::InMenu(_) | GroupShown::InMenuPresented { .. } => Vec::new(),
        };
        if let ShowcasedGroup::Menus(menus) = &mut group {
            menus.pin_groups(pinned_groups, config, clock);
        }
        let silenced_alerts = Task::done(ShowcaseMessage::Notification(
            NotificationMessage::Preference(ToastPreferenceMessage::AlertSoundLoaded(
                AlertSound::Silent,
            )),
        ));
        let opening_toasts = Task::batch(iter::once(silenced_alerts).chain(
            group.opening_toasts().iter().map(|toast| {
                Task::done(ShowcaseMessage::Notification(NotificationMessage::Served {
                    id: toast.id,
                    data: Box::new(toast.data.clone()),
                }))
            }),
        ));
        let mut group_menus = NodeStates::default();
        if let GroupShown::InMenuPresented { presentation, .. } = &scene.shown {
            let _unsaved_presentation = group_menus.update(
                GroupMenuMessage::PresentationLoaded(*presentation),
                config,
                clock,
            );
        }
        let state = ShowcaseState {
            scene,
            config: config.clone(),
            appearance,
            icon_catalog: IconCatalog::default(),
            desktop_entries: DesktopEntries::default(),
            favicons: Favicons::default(),
            controller_artwork: ControllerArtwork::decoded(),
            group,
            group_menus,
            hover_card,
            notifications: NotificationLayer::default(),
            clock,
            booted_at: clock,
            delivered_sample: sample(clock),
            pending_hover_replies: Vec::new(),
            pending_press_replies: Vec::new(),
            backdrop_photos: backdrop_photos.clone(),
            frosted_rows: Vec::new(),
        };
        (state, opening_toasts)
    }

    fn route_message(&mut self, message: ShowcaseMessage) -> Task<ShowcaseMessage> {
        match message {
            ShowcaseMessage::Interaction(interaction) => self.interact(interaction),
            ShowcaseMessage::NodeStates(message) => self.update_group_menus(message),
            ShowcaseMessage::HoverCardHideElapsed(kind) => {
                self.leave_popup_after_grace(kind);
                Task::none()
            }
            ShowcaseMessage::Notification(message) => self.update_notification(message),
            ShowcaseMessage::AppearancePresetApplied(preset) => {
                self.apply_appearance_preset(preset)
            }
            delivery => self.group.update(delivery, &self.config, self.clock),
        }
    }
}

impl Program for ShowcaseProgram {
    type State = ShowcaseState;
    type Message = ShowcaseMessage;
    type Theme = Theme;
    type Renderer = iced::Renderer;
    type Executor = executor::Default;

    fn name() -> &'static str {
        "sottomano_widget_scenes"
    }

    fn settings(&self) -> Settings {
        Settings {
            default_font: resolved_font_faces(&self.config.theme.font).regular,
            fonts: vec![Cow::Owned(self.config.theme.font.data.to_vec())],
            antialiasing: true,
            ..Settings::default()
        }
    }

    fn window(&self) -> Option<window::Settings> {
        Some(window::Settings {
            size: CANVAS,
            ..window::Settings::default()
        })
    }

    fn boot(&self) -> (ShowcaseState, Task<ShowcaseMessage>) {
        ShowcaseState::boot(SCENES[0], &self.config, &self.backdrop_photos, self.start)
    }

    fn presets(&self) -> &[Preset<ShowcaseState, ShowcaseMessage>] {
        &self.presets
    }

    fn update(&self, state: &mut ShowcaseState, message: ShowcaseMessage) -> Task<ShowcaseMessage> {
        let message_task = match message {
            ShowcaseMessage::SurfaceRegionsCollected(surface_regions) => {
                state.frosted_rows = frosted_blur_rectangles(&surface_regions);
                return Task::none();
            }
            ShowcaseMessage::Frame(clock) => state.advance_frame(clock),
            routed => state.route_message(routed),
        };
        state.track_open_menu();
        match state.scene.backdrop {
            SceneBackdrop::FrostablePhoto => message_task.chain(
                operate(SurfaceRegionsCollector::default())
                    .map(ShowcaseMessage::SurfaceRegionsCollected),
            ),
            SceneBackdrop::Transparent => message_task,
        }
    }

    fn view<'view>(
        &self,
        state: &'view ShowcaseState,
        _window: window::Id,
    ) -> Element<'view, ShowcaseMessage> {
        let gap = state.config.theme.spacing.item_gap;
        let panel_side = match state.group.position() {
            Position::Top => Vertical::Top,
            Position::Left => Vertical::Center,
            Position::Bottom => Vertical::Bottom,
        };
        let strip_padding = match state.group.position() {
            Position::Top | Position::Bottom => Padding::ZERO,
            Position::Left => Padding::from(gap),
        };
        let strip = container(state.group_strip())
            .padding(strip_padding)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(panel_side)
            .into();
        let photo_backdrop = (state.scene.backdrop == SceneBackdrop::FrostablePhoto)
            .then(|| FrostedBackdrop::new(&state.backdrop_photos, &state.frosted_rows).into());
        let layers = stack(
            photo_backdrop
                .into_iter()
                .chain(state.group.backdrop())
                .chain([strip, state.toast_layer()])
                .chain([state.hover_card_layer()]),
        )
        .width(Length::Fill)
        .height(Length::Fill);
        scripted_frames(state.clock.instant, layers).map(ShowcaseMessage::from)
    }

    fn subscription(&self, _state: &ShowcaseState) -> Subscription<ShowcaseMessage> {
        match self.pacing {
            Pacing::Realtime => {
                every(FRAME_INTERVAL).map(|_| ShowcaseMessage::Frame(Clock::real()))
            }
            Pacing::Scripted => Subscription::none(),
        }
    }

    fn theme(&self, state: &ShowcaseState, _window: window::Id) -> Option<Theme> {
        Some(configured_theme(&state.config.theme.palette))
    }

    fn style(&self, _state: &ShowcaseState, theme: &Theme) -> Style {
        Style {
            background_color: Color::TRANSPARENT,
            text_color: text_color(theme),
        }
    }
}

pub(super) fn scheme_palette(config: &Config, scheme: ColorMode) -> Palette {
    match scheme {
        ColorMode::Dark => config.theme.dark_palette.clone(),
        ColorMode::Light => config.theme.light_palette.clone(),
    }
}
