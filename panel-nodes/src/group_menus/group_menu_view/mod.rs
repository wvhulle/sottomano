use std::borrow::Cow;

use corredo::{
    engagement::Engagement,
    panel_button::panel_button,
    popovers::NestedMenuOpenTrigger,
    theming::{primary_weak_color, primary_weak_text_color},
    transitions::ExpansionState,
};
use iced::{
    Alignment, Background, Border, Element, Length,
    widget::{container, row, stack, text},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::{icon_glyph::IconGlyph, phosphor::Phosphor},
    hover_cards::{
        Gesture, HoverCardMessage, HoverTarget, MouseGesture, PopupMessage, PressAction,
        hover_card_body::shown_hover_card::{AlertLine, HoverCard, KeyChordAction},
        hover_card_content::HoverCardContent,
        hoverable,
        menu_key_hints::HintLetters,
    },
    icon_catalog::{icon_handle::IconHandle, window_icons::WindowAssets},
    menu_handles::node_key::NodeKey,
    shell_theme::{
        engaged_looks::status_glyph, shell_layer_appearance::LayerAppearance,
        status_look::StatusLook,
    },
};
use sottomano_toml_config::{
    Config, group_menus::MenuHintTrigger, screen_edges::Position, severity::Severity,
};

use crate::group_menus::group_menu_state::{GroupMenuTopic, NodeStates};

const BADGE_SCALE: f32 = 0.6;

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
    pub hint_letters: HintLetters,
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

impl<'model> TopicMenuNode<'model> {
    #[must_use]
    pub fn handle_gestures(&self) -> Vec<Gesture<NestedMenuOpenTrigger>> {
        let open_trigger = self.group_menus.presentation.open_trigger;
        match open_trigger {
            NestedMenuOpenTrigger::Press => {
                vec![Gesture::new(
                    MouseGesture::LeftClick,
                    self.toggle_description(),
                    open_trigger,
                )]
            }
            NestedMenuOpenTrigger::Hover => Vec::new(),
        }
    }

    fn toggle_description(&self) -> String {
        let topic_name = self.topic.title().to_lowercase();
        match self.handle_expansion {
            ExpansionState::Collapsed => format!("open the {topic_name} menu"),
            ExpansionState::Expanded => format!("close the {topic_name} menu"),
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
                MenuHandleBadge::ImageBadged(badge_image) => {
                    row![topic_glyph, badge_image.view(icon_size)]
                        .spacing(icon_size * 0.25)
                        .align_y(Alignment::Center)
                        .into()
                }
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
        let handle = self.handle_view(panel_position, on_hover);
        let hinted_handle = match self.hint_letters {
            HintLetters::Hidden => handle,
            HintLetters::Shown => stack![
                handle,
                container(hint_letter_badge(self.topic.hint_letter(), self.config))
                    .align_right(Length::Fill)
                    .align_bottom(Length::Fill)
            ]
            .into(),
        };
        row![hinted_handle, pinned_items]
            .align_y(Alignment::Center)
            .into()
    }

    #[must_use]
    pub fn handle_card(&self) -> HoverCard {
        HoverCard {
            keybinds: vec![KeyChordAction {
                chord: match self.config.group_menus.hint_trigger {
                    MenuHintTrigger::Hold => format!("Super+Ctrl+{}", self.topic.hint_letter()),
                    MenuHintTrigger::Tap => {
                        format!("Super+Ctrl, then {}", self.topic.hint_letter())
                    }
                },
                does: Cow::Owned(self.toggle_description()),
            }],
            ..HoverCard::new(
                Vec::new(),
                self.handle_press_actions(),
                self.alerts.lines.clone(),
            )
        }
    }
}

fn hint_letter_badge<'model, Message: 'model>(
    letter: char,
    config: &Config,
) -> Element<'model, Message> {
    let diameter_px = config.theme.font.small_text_size_px;
    container(
        text(letter.to_string())
            .size(diameter_px * BADGE_SCALE)
            .style(|theme| text::Style {
                color: Some(primary_weak_text_color(theme)),
            }),
    )
    .center_x(diameter_px)
    .center_y(diameter_px)
    .style(move |theme| container::Style {
        background: Some(Background::Color(primary_weak_color(theme))),
        border: Border::default().rounded(diameter_px / 2.0),
        ..container::Style::default()
    })
    .into()
}
