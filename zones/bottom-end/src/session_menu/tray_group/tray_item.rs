use corredo::{
    engagement::Engagement,
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{
        Caption, SectionBody, SectionContent, hover_card_source_delivery::HoverCard,
    },
    icon_catalog::drawable_icon_catalog::{DrawableIcon, DrawableIconSources, IconFreshness},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    desktop_windows_apps::{
        status_notifier_tray::{Status, TrayItem, TrayItemIcon, TrayTooltip},
        window_edge_placement::{Placement, WindowOwner},
    },
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
    theme_icons::icon_requests::{IconRequest, ItemThemePath, tray_item_icon_request},
};
use sottomano_toml_config::{
    Config,
    panel_menus::session_menu::tray::{ClickAction, TrayRule},
};

const UNIDENTIFIED_APP_ICON: &str = "application-x-executable";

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

pub(super) fn unidentified_tray_icon_request() -> IconRequest {
    tray_item_icon_request(UNIDENTIFIED_APP_ICON, &ItemThemePath::Unset)
}

fn tray_item_drawable(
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

pub(super) fn tray_item_section(item: &TrayItem) -> SectionBody {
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

#[derive(Clone, Copy)]
pub struct TrayRowFromParent<'parent> {
    pub item: &'parent TrayItem,
    pub items: &'parent SubscribedSnapshot<Vec<TrayItem>>,
    pub icon_sources: DrawableIconSources<'parent>,
    pub window_placement: &'parent Placement,
}

pub struct TrayItemRow {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum TrayItemMessage {
    Activate,
    Secondary,
    FocusWindow(WindowOwner),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for TrayItemMessage {
    fn from(message: NodeStateMessage) -> Self {
        TrayItemMessage::State(message)
    }
}

impl TrayItemRow {
    pub fn item_row_name(item: &TrayItem) -> NodeName {
        NodeName::Named(item.name.clone().into())
    }

    fn status_look(item: &TrayItem) -> StatusLook {
        StatusLook::default().engaged_as(match item.status {
            Status::NeedsAttention => Engagement::Engaged,
            _ => Engagement::AtRest,
        })
    }
}

impl PanelNode for TrayItemRow {
    type Message = TrayItemMessage;
    type FromParent<'parent> = TrayRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TrayItemMessage> {
        fn icon_view<'node>(
            config: &Config,
            from_parent: TrayRowFromParent<'_>,
            look: StatusLook,
        ) -> Element<'node, TrayItemMessage> {
            match tray_item_drawable(from_parent.icon_sources, &from_parent.item.icon) {
                Some(drawable_icon) => drawable_icon.handle.view(
                    config.theme.font.icon_size_px,
                    look.activity.image_opacity(),
                ),
                None => status_glyph(
                    IconGlyph::from(Phosphor::Question(Weight::Regular)),
                    look,
                    config.theme.font.icon_size_px,
                ),
            }
        }

        let look = Self::status_look(from_parent.item);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(Self::item_row_name(from_parent.item).to_string())
                        .icon(move |engagement| {
                            icon_view(config, from_parent, look.engaged_as(engagement))
                        })
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent, look))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(engagement) => {
                icon_view(config, from_parent, look.engaged_as(engagement))
            }
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, TrayItemMessage> {
        let rule = config.panel_menus.session.tray.rule(&from_parent.item.id);
        let window = TrayItemWindow::resolve(&rule, from_parent.item, from_parent.window_placement);
        NodeGestures {
            gestures: [
                tray_gesture(MouseGesture::LeftClick, rule.left_click, &window),
                tray_gesture(MouseGesture::MiddleClick, rule.middle_click, &window),
                tray_gesture(MouseGesture::RightClick, rule.right_click, &window),
            ]
            .into_iter()
            .flatten()
            .collect(),
        }
    }

    fn update(
        &mut self,
        message: TrayItemMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TrayItemMessage> {
        match message {
            TrayItemMessage::State(message) => self.state.update(message, parent_state),
            TrayItemMessage::Activate
            | TrayItemMessage::Secondary
            | TrayItemMessage::FocusWindow(_) => NodeAction::None,
        }
    }
}

impl CardedNode for TrayItemRow {
    fn name(&self) -> NodeName {
        NodeName::Named(self.state.key.name.clone())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([from_parent
            .items
            .section(|_| tray_item_section(from_parent.item))])
    }
}
