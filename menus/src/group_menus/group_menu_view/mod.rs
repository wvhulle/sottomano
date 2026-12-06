use std::iter::once;

use corredo::{
    engagement::Engagement,
    panel_button::panel_button,
    popovers::{
        CascadeDirection, MenuEntry, MenuRow, MenuRowContent, NestedMenuAction,
        NestedMenuOpenTrigger,
    },
    transitions::ExpansionState,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::{icon_glyph::IconGlyph, phosphor::Phosphor},
    hover_cards::{
        Gesture, HoverTarget, MouseGesture, PopupMessage, PressAction,
        hover_card_body::hover_card_source_delivery::HoverCard,
        hover_card_content::HoverCardContent, hoverable,
    },
    icon_catalog::{icon_handle::IconHandle, window_icons::WindowAssets},
    shell_theme::{
        engaged_looks::{glyph_looks, image_opacity, status_glyph},
        menu_row_metrics::menu_metrics,
        shell_layer_appearance::LayerAppearance,
        status_look::StatusLook,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{GroupEvent, GroupNode, IndicatorGroupContent},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{NodeAlerts, NodeKey, NodePlacement, PanelNode, row_node::RowNode},
    },
    group_menus::group_menu_state::{
        GroupMenuMessage, GroupMenuState, GroupMenuTopic, OpenGroupMenu, PanelItems,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

const BADGE_SCALE: f32 = 0.6;

mod group_menu_cascade;

type GroupsBuilder<'model> = Box<dyn Fn() -> Vec<IndicatorGroupContent<'model>> + 'model>;
type HandleAlerts<'model> = Box<dyn Fn(Clock) -> NodeAlerts + 'model>;
type HandleSources<'model> = Box<dyn Fn() -> Subscription<PanelMenusMessage> + 'model>;
type EntriesBuilder<'model> =
    Box<dyn Fn(CascadeDirection) -> Vec<MenuEntry<'model, NodeKey, GroupEvent>> + 'model>;

enum MenuContents<'model> {
    Groups,
    Entries(EntriesBuilder<'model>),
}

pub struct TopicMenuNode<'model> {
    topic: GroupMenuTopic,
    group_menus: &'model GroupMenuState,
    config: &'model Config,
    assets: WindowAssets<'model>,
    card_appearance: LayerAppearance,
    groups: GroupsBuilder<'model>,
    handle_badge: MenuHandleBadge,
    handle_alerts: HandleAlerts<'model>,
    handle_sources: HandleSources<'model>,
    handle_expansion: ExpansionState,
    contents: MenuContents<'model>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MenuHandleBadge {
    Unbadged,
    Badged(Phosphor),
    ImageBadged(IconHandle),
}

pub struct InspectionCard<'card, 'assets> {
    pub hover_card: &'card HoverCard,
    pub card_appearance: LayerAppearance,
    pub assets: WindowAssets<'assets>,
    pub clock: Clock,
}

impl InspectionCard<'_, '_> {
    #[must_use]
    pub fn view(&self, config: &Config) -> Element<'static, PopupMessage> {
        HoverCardContent::new(self.hover_card, config, self.assets, self.clock)
            .view(self.card_appearance.frame)
    }
}

pub(crate) struct GroupMenuMessenger {
    pub(crate) topic: GroupMenuTopic,
}

pub(crate) fn menu_event(message: GroupMenuMessage) -> GroupEvent {
    GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(message))
}

impl GroupMenuMessenger {
    pub(crate) fn menu_action(&self) -> impl Fn(NestedMenuAction<NodeKey>) -> GroupEvent + use<> {
        let menu = self.topic;
        move |action| menu_event(GroupMenuMessage::Menu { menu, action })
    }
}

impl<'model> TopicMenuNode<'model> {
    #[must_use]
    pub fn new(
        topic: GroupMenuTopic,
        group_menus: &'model GroupMenuState,
        config: &'model Config,
        assets: WindowAssets<'model>,
        card_appearance: LayerAppearance,
        groups: impl Fn() -> Vec<IndicatorGroupContent<'model>> + 'model,
    ) -> Self {
        Self {
            topic,
            group_menus,
            config,
            assets,
            card_appearance,
            groups: Box::new(groups),
            handle_badge: MenuHandleBadge::Unbadged,
            handle_alerts: Box::new(|_| NodeAlerts::default()),
            handle_sources: Box::new(Subscription::none),
            handle_expansion: ExpansionState::Collapsed,
            contents: MenuContents::Groups,
        }
    }

    #[must_use]
    pub fn with_cascade_entries(
        self,
        entries: impl Fn(CascadeDirection) -> Vec<MenuEntry<'model, NodeKey, GroupEvent>> + 'model,
    ) -> Self {
        Self {
            contents: MenuContents::Entries(Box::new(entries)),
            ..self
        }
    }

    #[must_use]
    pub fn with_handle_badge(self, handle_badge: MenuHandleBadge) -> Self {
        Self {
            handle_badge,
            ..self
        }
    }

    #[must_use]
    pub fn with_handle_alerts(self, handle_alerts: impl Fn(Clock) -> NodeAlerts + 'model) -> Self {
        Self {
            handle_alerts: Box::new(handle_alerts),
            ..self
        }
    }

    #[must_use]
    pub fn with_handle_sources(
        self,
        handle_sources: impl Fn() -> Subscription<PanelMenusMessage> + 'model,
    ) -> Self {
        Self {
            handle_sources: Box::new(handle_sources),
            ..self
        }
    }

    #[must_use]
    pub fn with_handle_expansion(self, handle_expansion: ExpansionState) -> Self {
        Self {
            handle_expansion,
            ..self
        }
    }

    #[must_use]
    pub fn topic(&self) -> GroupMenuTopic {
        self.topic
    }

    fn messenger(&self) -> GroupMenuMessenger {
        GroupMenuMessenger { topic: self.topic }
    }

    #[must_use]
    pub fn open_group_menu(&self) -> OpenGroupMenu {
        OpenGroupMenu {
            topic: self.topic,
            families: self
                .group_nodes()
                .iter()
                .map(|group| group.identity().family)
                .collect(),
        }
    }

    pub fn with_hovered_indicator<Read>(
        &self,
        target: &HoverTarget,
        read: impl FnOnce(&GroupIndicator<'model>) -> Read,
    ) -> Option<Read> {
        self.group_nodes()
            .into_iter()
            .find(|group| match target.headline_group() {
                Some(group_identity) => group.identity() == group_identity,
                None => target
                    .indicator_key()
                    .is_some_and(|indicator_key| indicator_key.group == *group.identity()),
            })?
            .with_hovered_indicator(target, read)
    }

    #[must_use]
    pub fn hovered_row(&self, target: &HoverTarget) -> Option<RowNode<'model>> {
        self.group_nodes()
            .iter()
            .find_map(|group| group.hovered_row(target))
    }

    #[must_use]
    pub fn hover_card(&self, target: &HoverTarget, clock: Clock) -> Option<HoverCard> {
        self.group_nodes()
            .iter()
            .find_map(|group| group.hover_card(target, clock))
    }

    #[must_use]
    pub fn pinned_groups(&self) -> Vec<GroupNode<'model>> {
        match self.group_menus.panel_items_in(self.topic) {
            PanelItems::Present => self
                .group_nodes()
                .into_iter()
                .filter(|group| {
                    self.group_menus.panel_items_of(group.identity()) == PanelItems::Present
                })
                .collect(),
            PanelItems::Absent => Vec::new(),
        }
    }

    #[must_use]
    pub fn handle_gestures(&self) -> Vec<Gesture<NestedMenuOpenTrigger>> {
        let open_trigger = self.group_menus.presentation.open_trigger;
        let topic_name = self.topic.title().to_lowercase();
        match open_trigger {
            NestedMenuOpenTrigger::Press => {
                let does = match self.handle_expansion {
                    ExpansionState::Collapsed => format!("open the {topic_name} menu"),
                    ExpansionState::Expanded => format!("close the {topic_name} menu"),
                };
                vec![Gesture::new(MouseGesture::LeftClick, does, open_trigger)]
            }
            NestedMenuOpenTrigger::Hover => Vec::new(),
        }
    }

    #[must_use]
    pub fn handle_press_actions(&self) -> Vec<PressAction> {
        self.handle_gestures()
            .iter()
            .map(PressAction::from)
            .collect()
    }

    fn handle_view(self, panel_position: Position, clock: Clock) -> Element<'model, GroupEvent> {
        let highest_alert_severity = self.alerts(clock).severity;
        let icon_size = self.config.theme.font.icon_size_px;
        let topic = self.topic;
        let handle_badge = self.handle_badge;
        let handle_look = move |engagement: Engagement| -> Element<'model, GroupEvent> {
            let state = StatusLook {
                severity: highest_alert_severity,
                ..StatusLook::default()
            }
            .engaged_as(engagement);
            let topic_glyph = status_glyph(IconGlyph::from(topic.glyph()), state, icon_size);
            match &handle_badge {
                MenuHandleBadge::Unbadged => topic_glyph,
                MenuHandleBadge::ImageBadged(badge_image) => row![
                    topic_glyph,
                    badge_image.view(icon_size, image_opacity(engagement))
                ]
                .spacing(icon_size * 0.25)
                .align_y(Alignment::Center)
                .into(),
                MenuHandleBadge::Badged(badge_glyph) => row![
                    topic_glyph,
                    status_glyph(
                        IconGlyph::from(*badge_glyph),
                        state,
                        icon_size * BADGE_SCALE
                    )
                ]
                .align_y(Alignment::End)
                .into(),
            }
        };
        hoverable(
            self.group_menus.presentation.open_trigger,
            panel_button(handle_look, panel_edge(panel_position))
                .opened(self.handle_expansion)
                .into(),
            HoverTarget::Node(NodeKey::Menu(topic)),
            GroupEvent::from,
        )
    }

    pub fn panel_views(
        self,
        panel_position: Position,
        clock: Clock,
    ) -> Vec<Element<'model, GroupEvent>> {
        let pinned_groups = self.pinned_groups();
        let pinned_views = pinned_groups
            .into_iter()
            .map(|group| group.view(NodePlacement::OnPanel(panel_position), clock));
        let handle = self.handle_view(panel_position, clock);
        once(handle).chain(pinned_views).collect()
    }
}

impl<'model> TopicMenuNode<'model> {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<GroupNode<'model>> {
        (self.groups)()
            .into_iter()
            .map(|content| {
                GroupNode::new(
                    content,
                    self.topic,
                    self.config,
                    self.group_menus,
                    self.assets,
                    self.card_appearance,
                )
            })
            .collect()
    }
}

impl<'model> PanelNode<'model> for TopicMenuNode<'model> {
    type Child = GroupNode<'model>;

    fn key(&self) -> NodeKey {
        NodeKey::Menu(self.topic)
    }

    fn sources(&self, _clock: Clock) -> Subscription<PanelMenusMessage> {
        (self.handle_sources)()
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        (self.handle_alerts)(clock)
    }

    fn children(&self, _clock: Clock) -> Vec<GroupNode<'model>> {
        self.group_nodes()
    }

    fn view(self, placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent> {
        match placement {
            NodePlacement::OnPanel(panel_position) => self.handle_view(panel_position, clock),
            NodePlacement::InMenu(row_layout) => {
                MenuRow::new(MenuRowContent::new(self.topic.title()).icon(glyph_looks(
                    self.topic.glyph().into(),
                    StatusLook::default(),
                    self.config.theme.font.icon_size_px,
                )))
                .view(row_layout, menu_metrics(self.config))
            }
            NodePlacement::Card => Space::new().into(),
        }
    }
}
