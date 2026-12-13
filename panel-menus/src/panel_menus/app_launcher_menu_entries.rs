use corredo::{
    popovers::{
        IconColumn, MenuEntry, MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout,
        MenuSubmenu,
    },
    theming::primary_color,
};
use iced::Element;
use sottomano_panel_nodes::app_launcher_menu::{
    AppLauncherMenu, AppLauncherMessage, AppLauncherSubmenu, InspectedApp,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        glyph_button::glyph_button,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    icon_catalog::drawable_icon_catalog::IconCatalog,
    menu_handles::node_key::NodeKey,
    shell_theme::{
        engaged_looks::{drawable_looks, glyph_looks},
        menu_row_metrics::menu_metrics,
        status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_app_catalog::{AppCategory, LaunchableApp},
    theme_icons::icon_requests::app_icon_request,
};
use sottomano_toml_config::Config;

use crate::group_events::GroupEvent;

const fn category_glyph(category: AppCategory) -> Phosphor {
    match category {
        AppCategory::Development => Phosphor::Code(Weight::Regular),
        AppCategory::Education => Phosphor::GraduationCap(Weight::Regular),
        AppCategory::Game => Phosphor::GameController(Weight::Regular),
        AppCategory::Graphics => Phosphor::Palette(Weight::Regular),
        AppCategory::Multimedia => Phosphor::FilmStrip(Weight::Regular),
        AppCategory::Network => Phosphor::Globe(Weight::Regular),
        AppCategory::Office => Phosphor::Briefcase(Weight::Regular),
        AppCategory::Science => Phosphor::Atom(Weight::Regular),
        AppCategory::Settings => Phosphor::Gear(Weight::Regular),
        AppCategory::System => Phosphor::Cpu(Weight::Regular),
        AppCategory::Utility => Phosphor::Wrench(Weight::Regular),
        AppCategory::Other => Phosphor::DotsThree(Weight::Regular),
    }
}

fn jump_button<'view>(
    launcher_menu: &AppLauncherMenu,
    app: &LaunchableApp,
    config: &Config,
) -> Option<Element<'view, GroupEvent>> {
    let open_windows = launcher_menu.usage.open_windows.get(&app.app_id)?;
    Some(glyph_button(
        Phosphor::ArrowSquareOut(Weight::Regular),
        config.theme.font.icon_size_px,
        primary_color,
        GroupEvent::from(AppLauncherMessage::JumpToWindow(
            open_windows.latest_focused_window,
        )),
    ))
}

fn app_entry<'view>(
    launcher_menu: &AppLauncherMenu,
    app: &LaunchableApp,
    icon_catalog: &IconCatalog,
    config: &Config,
    clock: Clock,
    card_view: &dyn Fn(Vec<Section>) -> Option<Element<'view, GroupEvent>>,
    row_layout: MenuRowLayout,
) -> MenuEntry<'view, NodeKey, GroupEvent> {
    let icon_size_px = config.theme.font.icon_size_px;
    let content = MenuRowContent::new(app.name.clone());
    let content = match icon_catalog.drawable_icon(&app_icon_request(&app.app_id)) {
        Some(drawable_icon) => content.icon(drawable_looks(drawable_icon.clone(), icon_size_px)),
        None => content,
    };
    let content = match jump_button(launcher_menu, app, config) {
        Some(jump_button) => content.value(jump_button),
        None => content,
    };
    let row = MenuRow::new(content)
        .on_press(GroupEvent::from(AppLauncherMessage::Launch(
            app.app_id.clone(),
        )))
        .on_enter(GroupEvent::from(AppLauncherMessage::InspectApp(
            app.app_id.clone(),
        )));
    let row = match launcher_menu.usage.open_windows.get(&app.app_id) {
        Some(open_windows) => row.on_right_press(GroupEvent::from(
            AppLauncherMessage::JumpToWindow(open_windows.latest_focused_window),
        )),
        None => row,
    };
    let item = MenuItem::new(
        row.view(row_layout, menu_metrics(config)),
        MenuRowEmphasis::Plain,
    );
    let inspected_card = match &launcher_menu.inspected_app {
        InspectedApp::App(app_id) if *app_id == app.app_id => {
            card_view(launcher_menu.app_hover_card(app_id, config, clock))
        }
        InspectedApp::App(_) | InspectedApp::Nothing => None,
    };
    match inspected_card {
        Some(card) => item.beside(card),
        None => item,
    }
    .into()
}

fn submenu_header<'view>(
    title: &'static str,
    glyph: Phosphor,
    config: &Config,
) -> Element<'view, GroupEvent> {
    let header_layout = MenuRowLayout::in_panel(IconColumn::Reserved);
    MenuRow::new(MenuRowContent::new(title).icon(glyph_looks(
        glyph.into(),
        StatusLook::default(),
        config.theme.font.icon_size_px,
    )))
    .view(header_layout, menu_metrics(config))
}

fn app_rows_layout<'app>(
    apps: impl IntoIterator<Item = &'app LaunchableApp>,
    icon_catalog: &IconCatalog,
) -> MenuRowLayout {
    let icon_column = IconColumn::shared_by(apps.into_iter().map(|app| {
        match icon_catalog.drawable_icon(&app_icon_request(&app.app_id)) {
            Some(_) => IconColumn::Reserved,
            None => IconColumn::Omitted,
        }
    }));
    MenuRowLayout::in_panel(icon_column)
}

#[must_use]
pub fn app_launcher_entries<'view>(
    launcher_menu: &AppLauncherMenu,
    icon_catalog: &IconCatalog,
    config: &Config,
    clock: Clock,
    output: &str,
    card_view: &dyn Fn(Vec<Section>) -> Option<Element<'view, GroupEvent>>,
) -> Vec<MenuEntry<'view, NodeKey, GroupEvent>> {
    let frequent_layout = app_rows_layout(launcher_menu.frequent_apps_on(output), icon_catalog);
    let frequent_entries: Vec<_> = launcher_menu
        .frequent_apps_on(output)
        .map(|app| {
            app_entry(
                launcher_menu,
                app,
                icon_catalog,
                config,
                clock,
                card_view,
                frequent_layout,
            )
        })
        .collect();
    let frequent_submenu = (!frequent_entries.is_empty()).then(|| {
        MenuSubmenu::new(
            NodeKey::LauncherSubmenu(AppLauncherSubmenu::Frequent),
            submenu_header(
                launcher_menu.frequent_scope(output).submenu_title(),
                Phosphor::ClockCounterClockwise(Weight::Regular),
                config,
            ),
            frequent_entries,
        )
        .into()
    });
    let category_submenus = launcher_menu
        .category_groups
        .iter()
        .filter(|group| !group.shown_apps.is_empty())
        .map(|group| {
            let category_layout = app_rows_layout(&group.shown_apps, icon_catalog);
            MenuSubmenu::new(
                NodeKey::LauncherSubmenu(AppLauncherSubmenu::Category(group.category)),
                submenu_header(
                    group.category.title(),
                    category_glyph(group.category),
                    config,
                ),
                group.shown_apps.iter().map(|app| {
                    app_entry(
                        launcher_menu,
                        app,
                        icon_catalog,
                        config,
                        clock,
                        card_view,
                        category_layout,
                    )
                }),
            )
            .into()
        });
    frequent_submenu
        .into_iter()
        .chain(category_submenus)
        .collect()
}
