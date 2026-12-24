use sottomano_panel_nodes::group_indicators::node_tree::hovered_card_key;
use sottomano_shell_themes::{
    layer_appearance::LayerAppearance,
    shell_appearance::{PanelsAppearance, ShellAppearance},
    shell_themes::ShellTheme,
};
mod showcased_menus;
use corredo::theming::{FrameStyle, ShadowCasting};
use iced::{Element, Task};
use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_panel_menus::{
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::window_menu_bar::WindowMenuBar,
};
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMenu,
    group_menus::{group_menu_state::NodeStates, group_menu_view::MenuHandleLook},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{HoverTarget, hover_card_body::shown_hover_card::ShownHoverCard},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    indicator_group_identity::IndicatorGroupFamily,
    window_list::WindowInspection,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::{Config, screen_edges::Position};

pub use self::showcased_menus::{MenuSeed, ShowcasedMenus};
use crate::{
    fixtures::{desktop_session::terminal_hover_inspection, hover_fetch_replies},
    showcase_message::{ShowcaseInteraction, ShowcaseMessage},
    showcased_group::{
        showcased_desktop_session::ShowcasedDesktopSession,
        showcased_toasts::{OpeningToast, ShowcasedToasts},
    },
};

pub mod showcased_desktop_session;
pub mod showcased_toasts;

pub const SHOWCASE_OUTPUT: &str = "widget-showcase";

#[must_use]
pub fn recorded_look() -> ShellAppearance {
    let clear_dark = ShellTheme::Clear.appearance(ColorMode::Dark);
    ShellAppearance {
        panels: PanelsAppearance {
            look: LayerAppearance {
                frame: FrameStyle {
                    opacity: 1.0,
                    shadow_casting: ShadowCasting::Cast,
                    ..clear_dark.panels.look.frame
                },
                ..clear_dark.panels.look
            },
            ..clear_dark.panels
        },
        ..clear_dark
    }
}

pub enum ShowcasedGroup {
    Menus(Box<ShowcasedMenus>),
    AppLauncher(Box<ShowcasedAppLauncher>),
    WindowMenuBar(Box<ShowcasedWindowMenuBar>),
    BottomPanel(Box<ShowcasedDesktopSession>),
    WorkspaceSidebar(Box<ShowcasedDesktopSession>),
    Toasts(Box<ShowcasedToasts>),
}

pub struct ShowcasedAppLauncher {
    pub group: AppLauncherMenu,
    pub icon_catalog: IconCatalog,
}

pub struct ShowcasedWindowMenuBar {
    pub group: WindowMenuBar,
    pub icon_catalog: IconCatalog,
}

impl ShowcasedGroup {
    #[must_use]
    pub fn seeded(seed: MenuSeed, config: &Config, clock: Clock) -> Self {
        ShowcasedGroup::Menus(Box::new(ShowcasedMenus::seeded(seed, config, clock)))
    }

    pub fn position(&self) -> Position {
        match self {
            ShowcasedGroup::Menus(menus) => menus.position,
            ShowcasedGroup::BottomPanel(_) | ShowcasedGroup::AppLauncher(_) => Position::Bottom,
            ShowcasedGroup::WorkspaceSidebar(_) => Position::Left,
            ShowcasedGroup::WindowMenuBar(_) | ShowcasedGroup::Toasts(_) => Position::Top,
        }
    }

    pub fn shown_families(&self) -> Vec<IndicatorGroupFamily> {
        match self {
            ShowcasedGroup::Menus(menus) => menus.families.clone(),
            ShowcasedGroup::AppLauncher(_)
            | ShowcasedGroup::WindowMenuBar(_)
            | ShowcasedGroup::BottomPanel(_)
            | ShowcasedGroup::WorkspaceSidebar(_)
            | ShowcasedGroup::Toasts(_) => Vec::new(),
        }
    }

    pub fn panel_groups<'view>(
        &'view self,
        config: &'view Config,
        group_menus: &'view NodeStates,
        clock: Clock,
    ) -> Vec<Element<'view, ShowcaseInteraction>> {
        match self {
            ShowcasedGroup::BottomPanel(session) => session.workspaces_and_windows(config, clock),
            ShowcasedGroup::WorkspaceSidebar(session) => session.sidebar_groups(config, clock),
            ShowcasedGroup::Menus(menus) => vec![
                menus
                    .panel_items(config, group_menus, clock)
                    .map(ShowcaseInteraction::from),
            ],
            ShowcasedGroup::AppLauncher(_)
            | ShowcasedGroup::WindowMenuBar(_)
            | ShowcasedGroup::Toasts(_) => Vec::new(),
        }
    }

    pub fn update(
        &mut self,
        message: ShowcaseMessage,
        config: &Config,
        clock: Clock,
    ) -> Task<ShowcaseMessage> {
        match (self, message) {
            (ShowcasedGroup::Menus(menus), ShowcaseMessage::PanelMenus(message)) => {
                menus.update(message, config, clock)
            }
            (
                ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session),
                ShowcaseMessage::OutputWindows(delivery),
            ) => {
                let _window_tasks = session.output_windows.update(delivery, clock);
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub fn interact(
        &mut self,
        group_interaction: IndicatorGroupInteraction,
        config: &Config,
        clock: Clock,
    ) -> Task<ShowcaseMessage> {
        match (self, group_interaction) {
            (ShowcasedGroup::Menus(menus), IndicatorGroupInteraction::PanelMenus(message)) => {
                menus.update(message, config, clock)
            }
            (
                ShowcasedGroup::AppLauncher(launcher),
                IndicatorGroupInteraction::AppLauncher(launcher_message),
            ) => {
                let _launcher_task = launcher.group.update(launcher_message, config);
                Task::none()
            }
            (
                ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session),
                IndicatorGroupInteraction::OutputWindows(interaction),
            ) => {
                let _window_task = session.output_windows.interact(interaction);
                Task::none()
            }
            (
                ShowcasedGroup::WindowMenuBar(menu_bar),
                IndicatorGroupInteraction::WindowMenuBar(interaction),
            ) => {
                let _menu_bar_action = menu_bar.group.interact(interaction, config, clock);
                Task::none()
            }
            _ => Task::none(),
        }
    }

    pub fn start_hovered_fetch(
        &mut self,
        target: &HoverTarget,
        config: &Config,
        clock: Clock,
    ) -> Vec<ShowcaseMessage> {
        if let ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session) =
            self
        {
            let _watched_window = session.output_windows.follow_window_inspection(
                &session.compositor,
                WindowInspection::from(target),
                config,
                clock,
            );
            return terminal_hover_inspection::on_hover(target)
                .into_iter()
                .map(ShowcaseMessage::OutputWindows)
                .collect();
        }
        target
            .indicator_key()
            .map(|indicator| &indicator.group)
            .or(target.headline_group())
            .map_or_else(Vec::new, hover_fetch_replies)
    }

    pub fn described_hover_card(
        &self,
        target: &HoverTarget,
        config: &Config,
        group_menus: &NodeStates,
        clock: Clock,
    ) -> Option<ShownHoverCard> {
        match self {
            ShowcasedGroup::Menus(menus) => {
                let card_key = hovered_card_key(target)?;
                menus
                    .card(&card_key, config, group_menus, clock)
                    .map(|row_card| row_card.shown_for(target, &card_key, Vec::new()))
            }
            ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session) => {
                session
                    .standalone_hover_card(target, config, clock)
                    .map(ShownHoverCard::Floating)
            }
            ShowcasedGroup::AppLauncher(_)
            | ShowcasedGroup::WindowMenuBar(_)
            | ShowcasedGroup::Toasts(_) => None,
        }
    }

    pub fn compositor(&self) -> Option<&CompositorWindowState> {
        match self {
            ShowcasedGroup::BottomPanel(session) | ShowcasedGroup::WorkspaceSidebar(session) => {
                Some(&session.compositor)
            }
            ShowcasedGroup::Toasts(toasts) => Some(&toasts.compositor),
            ShowcasedGroup::AppLauncher(_)
            | ShowcasedGroup::WindowMenuBar(_)
            | ShowcasedGroup::Menus(_) => None,
        }
    }

    pub fn menu_handle_look(&self) -> MenuHandleLook {
        match self {
            ShowcasedGroup::Menus(menus) => {
                menus.menus.top_end.gaming.handle_look(&menus.icon_catalog)
            }
            _ => MenuHandleLook::default(),
        }
    }

    pub fn color_scheme(&self) -> Option<ColorMode> {
        match self {
            ShowcasedGroup::Menus(menus)
                if menus.families.contains(&IndicatorGroupFamily::DarkMode) =>
            {
                Some(menus.menus.top_end.display.dark_mode_group.scheme())
            }
            _ => None,
        }
    }

    pub fn opening_toasts(&self) -> &[OpeningToast] {
        match self {
            ShowcasedGroup::Toasts(toasts) => &toasts.opening,
            _ => &[],
        }
    }

    pub fn backdrop(&self) -> Option<Element<'_, ShowcaseInteraction>> {
        match self {
            ShowcasedGroup::Toasts(toasts) => Some(toasts.window_frames()),
            _ => None,
        }
    }
}
