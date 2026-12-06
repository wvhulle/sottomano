use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{MouseGesture, hover_card_body::Section},
    icon_catalog::drawable_icon_catalog::{DrawableIcon, DrawableIconSources, IconFreshness},
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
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
use crate::group_indicators::{
    indicator_controls::IndicatorPinning,
    indicator_drawing::NodeIcon,
    panel_node::{Held, Indicator, PanelNode, Press},
};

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

pub(super) fn tray_item_icon(
    icon_sources: DrawableIconSources<'_>,
    tray_item_icon: &TrayItemIcon,
) -> NodeIcon {
    match tray_item_drawable(icon_sources, tray_item_icon) {
        Some(drawable_icon) => NodeIcon::Image(drawable_icon.handle),
        None => NodeIcon::Glyph(IconGlyph::from(Phosphor::Question(Weight::Regular))),
    }
}

pub struct TrayItemNode<'model> {
    pub tray: &'model TrayGroup,
    pub item: &'model TrayItem,
    pub icon: NodeIcon,
    pub window: TrayItemWindow,
    pub left_click: ClickAction,
    pub middle_click: ClickAction,
    pub right_click: ClickAction,
}

impl<'model> PanelNode<'model> for TrayItemNode<'model> {
    type Message = TrayMessage;
    type Interaction = TrayMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.item.name.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        self.icon.clone()
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            activity: if self.item.status == Status::NeedsAttention {
                Activity::Engaged
            } else {
                Activity::On
            },
            ..StatusLook::default()
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.tray
            .items
            .hover_card_with(TrayGroup::item_hover_card(self.item))
    }
}

impl<'model> Indicator<'model> for TrayItemNode<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pinning(&self, _config: &Config) -> IndicatorPinning {
        IndicatorPinning::Unpinnable
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, TrayMessage> {
        let action = match gesture {
            MouseGesture::LeftClick => self.left_click,
            MouseGesture::MiddleClick => self.middle_click,
            MouseGesture::RightClick => self.right_click,
            MouseGesture::Scroll => return Press::Inert,
        };
        match click_message(action, &self.window, self.item) {
            Some(message) => Press::Does {
                does: click_hint(action, &self.window),
                interaction: message,
            },
            None => Press::Inert,
        }
    }
}
