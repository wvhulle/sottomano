use std::borrow::Cow;

use corredo::{
    engagement::Engagement,
    popovers::NestedMenuOpenTrigger,
    theming::{primary_weak_color, primary_weak_text_color},
    transitions::ExpansionState,
};
use iced::{
    Alignment, Background, Border, Element, Length,
    widget::{container, row, stack},
};
use sottomano_shell_themes::layer_appearance::LayerAppearance;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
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
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::hint_letter_text,
    },
};
use sottomano_toml_config::{Config, group_menus::MenuHintTrigger, severity::Severity};

use crate::group_menus::group_menu_state::{GroupMenuTopic, NodeStates};

pub struct TopicAlerts {
    pub severity: Severity,
    pub lines: Vec<AlertLine>,
}

pub struct TopicMenuNode<'model> {
    pub topic: GroupMenuTopic,
    pub group_menus: &'model NodeStates,
    pub config: &'model Config,
    pub assets: WindowAssets<'model>,
    pub handle_look: MenuHandleLook,
    pub alerts: TopicAlerts,
    pub handle_expansion: ExpansionState,
    pub hint_letters: HintLetters,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MenuHandleLook {
    pub icon: MenuHandleIcon,
    pub badge: MenuHandleBadge,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum MenuHandleIcon {
    #[default]
    TopicGlyph,
    Image(IconHandle),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum MenuHandleBadge {
    #[default]
    Unbadged,
    Badged(Phosphor),
}

const CORNER_BADGE_SCALE: f32 = 0.75;
const CORNER_BADGE_CONTENT_SCALE: f32 = 0.7;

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
        on_hover: impl Fn(HoverCardMessage) -> Message + 'model,
    ) -> Element<'model, Message> {
        let icon_size = self.config.theme.font.icon_size_px;
        let handle_icon = match &self.handle_look.icon {
            MenuHandleIcon::TopicGlyph => status_glyph(
                IconGlyph::from(self.topic.glyph()),
                StatusLook {
                    severity: self.alerts.severity,
                    ..StatusLook::default()
                }
                .engaged_as(match self.handle_expansion {
                    ExpansionState::Expanded => Engagement::Engaged,
                    ExpansionState::Collapsed => Engagement::AtRest,
                }),
                icon_size,
            ),
            MenuHandleIcon::Image(icon_image) => icon_image.view(icon_size),
        };
        hoverable(
            self.group_menus.presentation.open_trigger,
            handle_icon,
            HoverTarget::Node(NodeKey::Menu(self.topic)),
            on_hover,
        )
    }

    pub fn panel_view<Message: Clone + 'model>(
        &self,
        pinned_items: Element<'model, Message>,
        on_hover: impl Fn(HoverCardMessage) -> Message + 'model,
    ) -> Element<'model, Message> {
        let handle = self.handle_view(on_hover);
        let diameter_px = self.config.theme.font.icon_size_px * CORNER_BADGE_SCALE;
        let content_size_px = diameter_px * CORNER_BADGE_CONTENT_SCALE;
        let badge_content = match self.hint_letters {
            HintLetters::Shown => {
                hint_letter_text(self.topic.hint_letter(), content_size_px).into()
            }
            HintLetters::Hidden => match &self.handle_look.badge {
                MenuHandleBadge::Badged(badge_glyph) => {
                    IconGlyph::from(*badge_glyph).view(content_size_px, primary_weak_text_color)
                }
                MenuHandleBadge::Unbadged => {
                    return row![handle, pinned_items].align_y(Alignment::Center).into();
                }
            },
        };
        let badged_handle = stack![
            handle,
            container(corner_badge(badge_content, diameter_px))
                .align_right(Length::Fill)
                .align_bottom(Length::Fill)
        ];
        row![badged_handle, pinned_items]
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

fn corner_badge<'model, Message: 'model>(
    badge_content: Element<'model, Message>,
    diameter_px: f32,
) -> Element<'model, Message> {
    container(badge_content)
        .center_x(diameter_px)
        .center_y(diameter_px)
        .style(move |theme| container::Style {
            background: Some(Background::Color(primary_weak_color(theme))),
            border: Border::default().rounded(diameter_px / 2.0),
            ..container::Style::default()
        })
        .into()
}
