use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::press_actions::{MouseGesture, PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGesture, NodeGestures, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
    icon_catalog::drawable_icon_catalog::{DrawableIcon, DrawableIconSources, ShownIcon},
};
use sottomano_system_readings::{
    Source,
    desktop_windows_apps::{
        status_notifier_tray::{TrayItem, TrayItemIcon, TrayItemsSource, TrayTooltip},
        window_edge_placement::{Placement, WindowOwner},
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
    theme_icons::icon_requests::tray_item_icon_request,
};
use sottomano_toml_config::{
    Config,
    element_visibility::ElementVisibility,
    panel_menus::session_menu::tray::{ClickAction, TrayRule},
};

use super::{TrayGroup, TrayInput};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TrayItemWindow {
    Open(WindowOwner),
    NotOpen,
}

impl TrayItemWindow {
    fn resolve(rule: &TrayRule, item: &TrayItem, window_placement: &Placement) -> Self {
        let owner = match &rule.window_app_id {
            Some(window_app_id) => WindowOwner::App(window_app_id.clone()),
            None => match item.owner {
                OwnerProcess::Identified(pid) => WindowOwner::Process(pid),
                OwnerProcess::Unidentified => return TrayItemWindow::NotOpen,
            },
        };
        match window_placement.window_owned_by(&owner) {
            Some(_) => TrayItemWindow::Open(owner),
            None => TrayItemWindow::NotOpen,
        }
    }
}

fn tray_click(action: ClickAction, window: &TrayItemWindow) -> Option<TrayItemMessage> {
    match (action, window) {
        (ClickAction::ActivateItem, _) | (ClickAction::FocusAppWindow, TrayItemWindow::NotOpen) => {
            Some(TrayItemMessage::Activate)
        }
        (ClickAction::SecondaryActivateItem, _) => Some(TrayItemMessage::Secondary),
        (ClickAction::FocusAppWindow, TrayItemWindow::Open(owner)) => {
            Some(TrayItemMessage::FocusWindow(owner.clone()))
        }
        (ClickAction::Ignore, _) => None,
    }
}

const fn click_hint(action: ClickAction, window: &TrayItemWindow) -> &'static str {
    match (action, window) {
        (ClickAction::FocusAppWindow, TrayItemWindow::NotOpen) => {
            ClickAction::ActivateItem.press_hint()
        }
        _ => action.press_hint(),
    }
}

fn tray_gesture<'node>(
    gesture: MouseGesture,
    action: ClickAction,
    window: &TrayItemWindow,
) -> Option<NodeGesture<'node, TrayItemMessage>> {
    Some(NodeGesture {
        gesture,
        does: click_hint(action, window).into(),
        response: GestureResponse::Sends(tray_click(action, window)?),
    })
}

fn tray_item_icon(
    icon_sources: DrawableIconSources<'_>,
    tray_item_icon: &TrayItemIcon,
    config: &Config,
) -> ShownIcon {
    match tray_item_icon {
        TrayItemIcon::Pixmap(pixels) => ShownIcon::Drawable(DrawableIcon {
            handle: icon_sources.pixmap_handles.pixmap_handle(pixels),
            design_side_px: pixels.width().max(pixels.height()) as f32,
        }),
        TrayItemIcon::Named {
            icon_name,
            item_theme_path,
        } => icon_sources
            .icon_catalog
            .drawable_icon(&tray_item_icon_request(icon_name, item_theme_path))
            .shown(config),
        TrayItemIcon::NoIcon => ShownIcon::Missing,
    }
}

fn tray_item_section(item: &TrayItem) -> SectionBody {
    match &item.tooltip {
        TrayTooltip::NoTooltip if item.name.is_empty() => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no tooltip".into()),
        },
        TrayTooltip::NoTooltip => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(item.name.clone()),
        },
        TrayTooltip::TitleOnly(title) => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(title.clone()),
        },
        TrayTooltip::BodyOnly(body) => SectionBody {
            caption: Caption::Captioned(item.name.clone()),
            content: SectionContent::Paragraph(body.clone()),
        },
        TrayTooltip::TitledBody { title, body } => SectionBody {
            caption: Caption::Captioned(title.clone()),
            content: SectionContent::Paragraph(body.clone()),
        },
    }
}

#[derive(Debug, Clone)]
pub enum TrayItemMessage {
    Activate,
    Secondary,
    FocusWindow(WindowOwner),
}

struct ConfiguredClick {
    gesture: MouseGesture,
    action: ClickAction,
}

fn configured_clicks(rule: &TrayRule) -> [ConfiguredClick; 3] {
    [
        ConfiguredClick {
            gesture: MouseGesture::LeftClick,
            action: rule.left_click,
        },
        ConfiguredClick {
            gesture: MouseGesture::MiddleClick,
            action: rule.middle_click,
        },
        ConfiguredClick {
            gesture: MouseGesture::RightClick,
            action: rule.right_click,
        },
    ]
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrayItemSection {
    Tooltip,
}

pub struct TrayItemIndicator {
    pub state: ChildState,
    pub item: TrayItem,
    pub sections: BTreeMap<TrayItemSection, SectionNode<TrayItemIndicator>>,
}

impl TrayItemIndicator {
    pub(crate) fn listed_sections() -> BTreeMap<TrayItemSection, SectionNode<TrayItemIndicator>> {
        BTreeMap::from([(
            TrayItemSection::Tooltip,
            SectionNode::<TrayItemIndicator>::listed(
                TrayItemsSource::NAME,
                |node, input, _config, _clock| {
                    input.items.section(|_items| tray_item_section(&node.item))
                },
            ),
        )])
    }
}

impl From<TrayItem> for TrayItemIndicator {
    fn from(item: TrayItem) -> Self {
        Self {
            state: ChildState::default(),
            item,
            sections: Self::listed_sections(),
        }
    }
}

impl Display for TrayItemIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.item.name)
    }
}

impl Index<TrayItemSection> for TrayItemIndicator {
    type Output = SectionNode<TrayItemIndicator>;

    fn index(&self, section: TrayItemSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for TrayItemIndicator {
    type ChildKey = TrayItemSection;
    type Child = SectionNode<TrayItemIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TrayInput<'parent>;
    type Message = TrayItemMessage;

    fn child_keys(&self) -> impl Iterator<Item = TrayItemSection> {
        self.sections.keys().copied()
    }
}

impl TrayItemIndicator {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Tray(Weight::Regular).into()
    }
}

impl IndicatorNode<TrayGroup> for TrayItemIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: TrayInput<'_>, _clock: Clock) -> Presence {
        match input.tray_config.rule(&self.item.id).icon {
            ElementVisibility::Shown => Presence::Listed,
            ElementVisibility::Hidden => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: TrayInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TrayItemMessage> {
        tray_item_icon(input.icon_sources, &self.item.icon, config)
            .view(config.theme.font.icon_size_px)
    }

    fn gestures<'node>(
        &'node self,
        input: TrayInput<'node>,
        _config: &'node Config,
    ) -> NodeGestures<'node, TrayItemMessage> {
        let rule = input.tray_config.rule(&self.item.id);
        let window = TrayItemWindow::resolve(&rule, &self.item, input.window_placement);
        NodeGestures {
            gestures: configured_clicks(&rule)
                .into_iter()
                .filter_map(|click| tray_gesture(click.gesture, click.action, &window))
                .collect(),
        }
    }

    fn press_actions(&self) -> Vec<PressAction> {
        configured_clicks(&TrayRule::default())
            .into_iter()
            .filter(|click| !matches!(click.action, ClickAction::Ignore))
            .map(|click| PressAction {
                gesture: click.gesture,
                does: click.action.press_hint().into(),
            })
            .collect()
    }
}
