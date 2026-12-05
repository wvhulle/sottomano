use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    icon_catalog::drawable_icon_catalog::{
        DrawableIcon, DrawableIconSources, IconCatalog, IconFreshness,
    },
    shell_theme::status_look::Activity,
};
use sottomano_system_readings::{
    desktop_windows_apps::{
        status_notifier_tray::{Status, TrayItem, TrayItemIcon},
        window_edge_placement::WindowOwner,
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
    theme_icons::icon_requests::{IconRequest, ItemThemePath, tray_item_icon_request},
};
use sottomano_toml_config::{
    Config,
    panel_menus::session_menu::tray::{ClickAction, TrayRule},
};

use super::{TrayGroup, TrayMessage};
use crate::group_indicators::{group_indicator::GroupIndicator, indicator_drawing::IndicatorIcon};

const UNIDENTIFIED_APP_ICON: &str = "application-x-executable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TrayItemWindow {
    Open(WindowOwner),
    NotOpen,
}

impl TrayItemWindow {
    pub(super) fn resolve(
        rule: &TrayRule,
        item: &TrayItem,
        window_matches: &dyn Fn(&WindowOwner) -> bool,
    ) -> Self {
        let owner = match &rule.window_app_id {
            Some(window_app_id) => WindowOwner::App(window_app_id.clone()),
            None => match item.owner {
                OwnerProcess::Identified(pid) => WindowOwner::Process(pid),
                OwnerProcess::Unidentified => return Self::NotOpen,
            },
        };
        if window_matches(&owner) {
            Self::Open(owner)
        } else {
            Self::NotOpen
        }
    }
}

pub(super) fn click_message(
    action: ClickAction,
    item_window: &TrayItemWindow,
    item: &TrayItem,
) -> Option<TrayMessage> {
    match (action, item_window) {
        (ClickAction::ActivateItem, _) | (ClickAction::FocusAppWindow, TrayItemWindow::NotOpen) => {
            Some(TrayMessage::Activate(item.address.clone()))
        }
        (ClickAction::SecondaryActivateItem, _) => {
            Some(TrayMessage::Secondary(item.address.clone()))
        }
        (ClickAction::FocusAppWindow, TrayItemWindow::Open(owner)) => {
            Some(TrayMessage::FocusWindow {
                owner: owner.clone(),
                address: item.address.clone(),
            })
        }
        (ClickAction::Ignore, _) => None,
    }
}

pub(super) const fn click_hint(action: ClickAction, item_window: &TrayItemWindow) -> &'static str {
    match (action, item_window) {
        (ClickAction::FocusAppWindow, TrayItemWindow::NotOpen) => {
            ClickAction::ActivateItem.press_hint()
        }
        _ => action.press_hint(),
    }
}

pub(super) fn unidentified_tray_icon_request() -> IconRequest {
    tray_item_icon_request(UNIDENTIFIED_APP_ICON, &ItemThemePath::Unset)
}

pub(super) fn tray_item_drawable(
    icon_sources: DrawableIconSources<'_>,
    tray_item_icon: &TrayItemIcon,
) -> Option<DrawableIcon> {
    let catalog_drawable =
        |request: &IconRequest| icon_sources.icon_catalog.drawable_icon(request).cloned();
    let unidentified_drawable = || catalog_drawable(&unidentified_tray_icon_request());
    match tray_item_icon {
        TrayItemIcon::Pixmap(pixels) => Some(DrawableIcon {
            handle: icon_sources.pixmap_handles.pixmap_handle(pixels),
            design_side_px: pixels.width().max(pixels.height()) as f32,
            freshness: IconFreshness::Current,
        }),
        TrayItemIcon::Named {
            icon_name,
            item_theme_path,
        } => catalog_drawable(&tray_item_icon_request(icon_name, item_theme_path))
            .or_else(unidentified_drawable),
        TrayItemIcon::NoIcon => unidentified_drawable(),
    }
}

fn tray_item_icon(
    icon_sources: DrawableIconSources<'_>,
    tray_item_icon: &TrayItemIcon,
) -> IndicatorIcon {
    match tray_item_drawable(icon_sources, tray_item_icon) {
        Some(drawable_icon) => IndicatorIcon::Image(drawable_icon.handle),
        None => IndicatorIcon::Glyph(IconGlyph::from(Phosphor::Question(Weight::Regular))),
    }
}

impl TrayGroup {
    pub(super) fn tray_item_rows<'view>(
        &'view self,
        config: &'view Config,
        icon_catalog: &'view IconCatalog,
        window_matches: &dyn Fn(&WindowOwner) -> bool,
    ) -> Vec<GroupIndicator<'view>> {
        self.visible(config)
            .into_iter()
            .map(|item| {
                let item_rule = config.panel_menus.session.tray.rule(&item.id);
                let item_window = TrayItemWindow::resolve(&item_rule, item, window_matches);
                let icon_sources = DrawableIconSources {
                    icon_catalog,
                    pixmap_handles: &self.pixmap_handles,
                };
                let activity = if item.status == Status::NeedsAttention {
                    Activity::Engaged
                } else {
                    Activity::On
                };
                let tray_row = GroupIndicator::icon_only(
                    item.name.clone(),
                    tray_item_icon(icon_sources, &item.icon),
                )
                .unpinnable()
                .with_activity(activity)
                .with_hover_card(Box::new(move |_| {
                    self.items.hover_card_with(Self::item_hover_card(item))
                }));
                let left_click = item_rule.left_click;
                let tray_row = match click_message(left_click, &item_window, item) {
                    Some(message) => {
                        tray_row.on_press(click_hint(left_click, &item_window), message)
                    }
                    None => tray_row,
                };
                let middle_click = item_rule.middle_click;
                let tray_row = match click_message(middle_click, &item_window, item) {
                    Some(message) => {
                        tray_row.on_middle_press(click_hint(middle_click, &item_window), message)
                    }
                    None => tray_row,
                };
                let right_click = item_rule.right_click;
                match click_message(right_click, &item_window, item) {
                    Some(message) => {
                        tray_row.on_right_press(click_hint(right_click, &item_window), message)
                    }
                    None => tray_row,
                }
            })
            .collect()
    }
}
