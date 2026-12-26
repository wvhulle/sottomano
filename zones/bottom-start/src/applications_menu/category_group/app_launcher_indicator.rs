use std::{borrow::Cow, iter};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    press_actions::MouseGesture,
    theming::primary_color,
};
use iced::Element;
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_panel_nodes::group_indicators::node_tree::{
    GestureResponse, GroupState, IndicatorState, NodeGesture, NodeGestures, NodeStateMessage,
    PanelItem,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    icon_catalog::drawable_icon_catalog::{IconCatalog, ShownIcon},
    shell_theme::{engaged_looks::shown_icon_looks, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::{
    ShellSource,
    desktop_windows_apps::desktop_entry_app_catalog::{
        AppDescription, LaunchSurface, LaunchableApp, OpenAppWindows,
    },
    theme_icons::icon_requests::app_icon_request,
};
use sottomano_toml_config::Config;

#[derive(Debug, Clone)]
pub enum LauncherAppMessage {
    Launch,
    JumpToWindow(WindowId),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for LauncherAppMessage {
    fn from(message: NodeStateMessage) -> Self {
        LauncherAppMessage::State(message)
    }
}

pub enum AppWindowsShown<'group> {
    Open(&'group OpenAppWindows),
    NoneOpen,
}

pub struct AppLauncherIndicator<'group> {
    pub state: IndicatorState,
    pub app: &'group LaunchableApp,
    pub open_windows: AppWindowsShown<'group>,
}

impl ShellSource for AppLauncherIndicator<'_> {}

fn desktop_entry_body(
    indicator: &AppLauncherIndicator<'_>,
    _config: &Config,
    _clock: Clock,
) -> SectionBody {
    let app = indicator.app;
    let description_row = match &app.description {
        AppDescription::Described(description) => {
            vec![LabeledValue::new("Description", description.clone())]
        }
        AppDescription::Undescribed => Vec::new(),
    };
    let open_windows_row = match indicator.open_windows {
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

impl AppLauncherIndicator<'_> {
    fn gestures<'node>(&self) -> NodeGestures<'node, LauncherAppMessage> {
        let launch = NodeGesture {
            gesture: MouseGesture::LeftClick,
            does: Cow::Borrowed("launch the app"),
            response: GestureResponse::Sends(LauncherAppMessage::Launch),
        };
        let jump_to_window = match self.open_windows {
            AppWindowsShown::Open(open_windows) => vec![NodeGesture {
                gesture: MouseGesture::RightClick,
                does: Cow::Borrowed("focus its latest window"),
                response: GestureResponse::Sends(LauncherAppMessage::JumpToWindow(
                    open_windows.latest_focused_window,
                )),
            }],
            AppWindowsShown::NoneOpen => Vec::new(),
        };
        NodeGestures {
            gestures: iter::once(launch).chain(jump_to_window).collect(),
        }
    }

    fn shown_icon(&self, icon_catalog: &IconCatalog, config: &Config) -> ShownIcon {
        icon_catalog
            .drawable_icon(&app_icon_request(&self.app.app_id))
            .shown(config)
    }

    #[must_use]
    pub fn menu_item<'node>(
        &self,
        config: &Config,
        layout: MenuRowLayout,
        icon_catalog: &IconCatalog,
        group: &GroupState,
    ) -> MenuItem<'node, LauncherAppMessage> {
        let icon_size_px = config.theme.font.icon_size_px;
        let content = MenuRowContent::new(self.app.name.clone()).icon(shown_icon_looks(
            self.shown_icon(icon_catalog, config),
            icon_size_px,
        ));
        let content = match self.open_windows {
            AppWindowsShown::Open(open_windows) => content.value(glyph_button(
                Phosphor::ArrowSquareOut(Weight::Regular),
                icon_size_px,
                primary_color,
                LauncherAppMessage::JumpToWindow(open_windows.latest_focused_window),
            )),
            AppWindowsShown::NoneOpen => content,
        };
        let row = self
            .gestures()
            .menu_row(MenuRow::new(content.toggles(self.state.toggles(config))))
            .view(layout, menu_metrics(config));
        self.state.menu_item(row, group)
    }

    #[must_use]
    pub fn panel_item<'node>(
        &self,
        config: &Config,
        icon_catalog: &IconCatalog,
        group: &GroupState,
    ) -> Element<'node, LauncherAppMessage> {
        PanelItem::new(
            self.shown_icon(icon_catalog, config)
                .view(config.theme.font.icon_size_px),
        )
        .pressed_by(self.gestures())
        .view(&self.state, group, config)
    }

    #[must_use]
    pub fn hover_card(
        &self,
        config: &Config,
        clock: Clock,
        package_sections: Vec<Section>,
    ) -> HoverCard {
        self.gestures().hover_card(
            [Section::shell(
                "Desktop entry",
                self,
                config,
                clock,
                desktop_entry_body,
            )]
            .into_iter()
            .chain(package_sections),
        )
    }
}
