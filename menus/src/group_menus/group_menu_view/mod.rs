use corredo::{
    engagement::Engagement,
    panel_button::panel_button,
    popovers::{MenuEntry, NestedMenuAction, NestedMenuOpenTrigger},
    transitions::ExpansionState,
};
use iced::{Alignment, Element, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::{icon_glyph::IconGlyph, phosphor::Phosphor},
    hover_cards::{
        CardHeader, Gesture, HoverCardMessage, HoverTarget, MouseGesture, PopupMessage,
        PressAction,
        hover_card_body::hover_card_source_delivery::{AlertLine, HoverCard},
        hover_card_content::HoverCardContent,
        hoverable,
    },
    icon_catalog::{icon_handle::IconHandle, window_icons::WindowAssets},
    menu_handles::node_key::NodeKey,
    shell_theme::{
        engaged_looks::{image_opacity, status_glyph},
        shell_layer_appearance::LayerAppearance,
        status_look::StatusLook,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use crate::{
    group_indicators::{
        group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
        node_tree::CascadeGroup,
    },
    group_menus::group_menu_state::{GroupMenuMessage, GroupMenuTopic, NodeStates, OpenGroupMenu},
};

const BADGE_SCALE: f32 = 0.6;

mod group_menu_cascade;

pub enum MenuContents<'model> {
    Groups {
        groups: Vec<CascadeGroup<'model, GroupEvent>>,
        side_card: SideCard<'model>,
    },
    Entries(Vec<MenuEntry<'model, NodeKey, GroupEvent>>),
}

pub enum SideCard<'model> {
    Absent,
    Shown(Element<'model, GroupEvent>),
}

pub struct TopicAlerts {
    pub severity: Severity,
    pub lines: Vec<AlertLine>,
}

pub struct TopicMenuNode<'model> {
    pub topic: GroupMenuTopic,
    pub group_menus: &'model NodeStates,
    pub config: &'model Config,
    pub assets: WindowAssets<'model>,
    pub handle_badge: MenuHandleBadge,
    pub alerts: TopicAlerts,
    pub handle_expansion: ExpansionState,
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

pub(crate) fn menu_event(message: GroupMenuMessage) -> GroupEvent {
    GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(message))
}

fn menu_action(topic: GroupMenuTopic) -> impl Fn(NestedMenuAction<NodeKey>) -> GroupEvent + use<> {
    move |action| {
        menu_event(GroupMenuMessage::Menu {
            menu: topic,
            action,
        })
    }
}

impl<'model> TopicMenuNode<'model> {
    #[must_use]
    pub fn open_group_menu(&self, groups: &[CascadeGroup<'model, GroupEvent>]) -> OpenGroupMenu {
        OpenGroupMenu {
            topic: self.topic,
            families: groups.iter().map(|group| group.identity.family).collect(),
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

    fn handle_view<Message: Clone + 'model>(
        &self,
        panel_position: Position,
        on_hover: impl Fn(HoverCardMessage) -> Message + 'model,
    ) -> Element<'model, Message> {
        let highest_alert_severity = self.alerts.severity;
        let icon_size = self.config.theme.font.icon_size_px;
        let topic = self.topic;
        let handle_badge = self.handle_badge.clone();
        let handle_look = move |engagement: Engagement| -> Element<'model, Message> {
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
            on_hover,
        )
    }

    pub fn panel_view<Message: Clone + 'model>(
        &self,
        panel_position: Position,
        pinned_items: Element<'model, Message>,
        on_hover: impl Fn(HoverCardMessage) -> Message + 'model,
    ) -> Element<'model, Message> {
        row![self.handle_view(panel_position, on_hover), pinned_items]
            .align_y(Alignment::Center)
            .into()
    }

    #[must_use]
    pub fn handle_card(&self) -> Option<HoverCard> {
        HoverCard::new(
            Vec::new(),
            self.handle_press_actions(),
            self.alerts.lines.clone(),
            CardHeader::Unheaded,
        )
    }
}
