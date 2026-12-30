use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
    theming::primary_color,
};
use iced::Element;
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        glyph_button::glyph_button,
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        hover_source_value::HoverReadStage,
        installed_package_sections::{installed_nix_facts_section, installed_package_section},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::{
    ShellSource, Source,
    desktop_windows_apps::{
        desktop_entry_app_catalog::{AppDescription, LaunchSurface, LaunchableApp, OpenAppWindows},
        installed_app_package::InstalledAppPackageSource,
        nix_package_facts::NixPackageFactsSource,
    },
    theme_icons::icon_requests::app_icon_request,
};
use sottomano_toml_config::Config;

use super::{CategoryGroup, CategoryInput};

#[derive(Debug, Clone)]
pub enum LauncherAppMessage {
    Launch,
    JumpToWindow(WindowId),
}

enum AppWindowsShown<'group> {
    Open(&'group OpenAppWindows),
    NoneOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppWindowPresence {
    NoneOpen,
    Open,
}

struct ShownDesktopEntry<'group> {
    app: &'group LaunchableApp,
    open_windows: AppWindowsShown<'group>,
}

impl ShellSource for ShownDesktopEntry<'_> {}

fn desktop_entry_body(
    entry: &ShownDesktopEntry<'_>,
    _config: &Config,
    _clock: Clock,
) -> SectionBody {
    let app = entry.app;
    let description_row = match &app.description {
        AppDescription::Described(description) => {
            vec![LabeledValue::new("Description", description.clone())]
        }
        AppDescription::Undescribed => Vec::new(),
    };
    let open_windows_row = match entry.open_windows {
        AppWindowsShown::Open(open_windows) => vec![LabeledValue::new(
            "Open windows",
            open_windows.window_count.to_string(),
        )],
        AppWindowsShown::NoneOpen => Vec::new(),
    };
    let terminal_row = match app.launch_surface {
        LaunchSurface::Terminal => vec![LabeledValue::new("Runs in", "a terminal".to_owned())],
        LaunchSurface::Graphical => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [LabeledValue::new("App", app.name.clone())]
            .into_iter()
            .chain(description_row)
            .chain(open_windows_row)
            .chain(terminal_row),
    ))
}

pub struct AppLauncher {
    pub state: ChildState,
    pub app: LaunchableApp,
    pub sections: BTreeMap<AppLauncherSection, SectionNode<AppLauncher>>,
    pub press_states: PressStates<AppLauncher, AppWindowPresence>,
}

impl AppLauncher {
    pub(crate) fn listed_sections() -> BTreeMap<AppLauncherSection, SectionNode<AppLauncher>> {
        BTreeMap::from([
            (
                AppLauncherSection::DesktopEntry,
                SectionNode::<AppLauncher>::listed(
                    "Desktop entry",
                    |node, input, config, clock| {
                        Section::shell(
                            "Desktop entry",
                            &ShownDesktopEntry {
                                app: &node.app,
                                open_windows: node.open_windows(input),
                            },
                            config,
                            clock,
                            desktop_entry_body,
                        )
                    },
                ),
            ),
            (
                AppLauncherSection::InstalledPackage,
                SectionNode::<AppLauncher> {
                    title: InstalledAppPackageSource::NAME,
                    presence: AppLauncher::package_presence,
                    draw: |_node, input, _config, _clock| {
                        input.installed_package.section(installed_package_section)
                    },
                },
            ),
            (
                AppLauncherSection::PackageFacts,
                SectionNode::<AppLauncher> {
                    title: NixPackageFactsSource::NAME,
                    presence: AppLauncher::package_presence,
                    draw: |_node, input, _config, _clock| {
                        input.package_facts.section(installed_nix_facts_section)
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<AppLauncher, AppWindowPresence> {
        PressStates {
            current: |node, input| {
                PressOffer::Offered(match node.open_windows(input) {
                    AppWindowsShown::Open(_) => AppWindowPresence::Open,
                    AppWindowsShown::NoneOpen => AppWindowPresence::NoneOpen,
                })
            },
            presses: BTreeMap::from([
                (AppWindowPresence::NoneOpen, vec![launch_press()]),
                (AppWindowPresence::Open, vec![launch_press(), focus_press()]),
            ]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppLauncherSection {
    DesktopEntry,
    InstalledPackage,
    PackageFacts,
}

fn launch_press() -> PressNode<AppLauncher, AppWindowPresence> {
    PressNode {
        gesture: MouseGesture::LeftClick,
        does: "launch the app",
        respond: |_node, _windows, _input, _config| {
            GestureResponse::Sends(LauncherAppMessage::Launch)
        },
    }
}

fn focus_press() -> PressNode<AppLauncher, AppWindowPresence> {
    PressNode {
        gesture: MouseGesture::RightClick,
        does: "focus its latest window",
        respond: |node: &AppLauncher, _windows, input, _config| {
            GestureResponse::Sends(match node.open_windows(input) {
                AppWindowsShown::Open(open_windows) => {
                    LauncherAppMessage::JumpToWindow(open_windows.latest_focused_window)
                }
                AppWindowsShown::NoneOpen => LauncherAppMessage::Launch,
            })
        },
    }
}

impl From<LaunchableApp> for AppLauncher {
    fn from(app: LaunchableApp) -> Self {
        Self {
            state: ChildState::default(),
            app,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl AppLauncher {
    fn open_windows<'node>(&self, input: CategoryInput<'node>) -> AppWindowsShown<'node> {
        match input.app_launches.usage.open_windows.get(&self.app.app_id) {
            Some(open_windows) => AppWindowsShown::Open(open_windows),
            None => AppWindowsShown::NoneOpen,
        }
    }

    fn package_presence(&self, input: CategoryInput<'_>) -> Presence {
        match &input.installed_package.hover_read {
            HoverReadStage::Reading { source, .. }
                if source.app_program.app_id == self.app.app_id =>
            {
                Presence::Listed
            }
            HoverReadStage::Reading { .. } | HoverReadStage::Idle => Presence::Unlisted,
        }
    }
}

impl Display for AppLauncher {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.app.name)
    }
}

impl Index<AppLauncherSection> for AppLauncher {
    type Output = SectionNode<AppLauncher>;

    fn index(&self, section: AppLauncherSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for AppLauncher {
    type ChildKey = AppLauncherSection;
    type Child = SectionNode<AppLauncher>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CategoryInput<'parent>;
    type Message = LauncherAppMessage;

    fn child_keys(&self) -> impl Iterator<Item = AppLauncherSection> {
        self.sections.keys().copied()
    }
}

impl AppLauncher {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::AppWindow(Weight::Regular).into()
    }
}

impl IndicatorNode<CategoryGroup> for AppLauncher {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: CategoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LauncherAppMessage> {
        input
            .icon_catalog
            .drawable_icon(&app_icon_request(&self.app.app_id))
            .shown(config)
            .view(config.theme.font.icon_size_px)
    }
    fn value<'node>(
        &'node self,
        input: CategoryInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, LauncherAppMessage> {
        match self.open_windows(input) {
            AppWindowsShown::Open(open_windows) => ControlledValue::Uncontrolled(glyph_button(
                Phosphor::ArrowSquareOut(Weight::Regular),
                config.theme.font.icon_size_px,
                primary_color,
                LauncherAppMessage::JumpToWindow(open_windows.latest_focused_window),
            )),
            AppWindowsShown::NoneOpen => ControlledValue::Absent,
        }
    }

    fn pinned_view<'node>(
        &'node self,
        input: CategoryInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, LauncherAppMessage> {
        self.icon(input, config, clock)
    }

    fn gestures<'node>(
        &'node self,
        input: CategoryInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, LauncherAppMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
