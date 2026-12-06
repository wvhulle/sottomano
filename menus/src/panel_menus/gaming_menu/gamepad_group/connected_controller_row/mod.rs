use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};

use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
};
mod connected_controller_row;

use std::{iter::once, path::Path};

use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, dictionary_table,
            hover_card_figure_payloads::{DiagramCallout, controller_diagram_widget},
        },
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::gamepad_controller_input::{
    evdev_gamepad_devices::{
        ConnectedGamepad, ControllerIdentity, GamepadOrigin, PhysicalGamepadLink,
    },
    player_indicator_leds::LitPlayer,
};
use sottomano_toml_config::{
    panel_menus::gaming_menu::gamepad_bindings::{
        ButtonRole, ClaimedButton, CompositorAction, GamepadBindingsConfig, StickDirection,
        StickSharing,
    },
    severity::Severity,
};

use super::{
    ControllerCustody,
    controller_button_labels::ControllerFamily,
    diagram_anchor_mapping::{button_anchor, stick_anchor},
    steam_input_route::{connection_rows, steam_input_note},
};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IdentityOrdinal, ReadoutLabel},
};

const DIRECTION_ARROWS: &[char] = &['←', '→', '↑', '↓', ' '];

#[derive(Debug, Clone, Copy)]
pub enum ControllerMarking<'snapshot> {
    PlayerLights(&'snapshot LitPlayer),
    PairedAlias(&'snapshot str),
    IconOnly,
}

impl ControllerMarking<'_> {
    fn identity_ordinal(self) -> Option<u8> {
        match self {
            ControllerMarking::PlayerLights(lit_player) => Some(lit_player.number),
            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => None,
        }
    }

    fn alias_label(self, model_name: &str) -> Option<String> {
        match self {
            ControllerMarking::PairedAlias(alias) => Some(distinguishing_name(alias, model_name)),
            ControllerMarking::PlayerLights(_) | ControllerMarking::IconOnly => None,
        }
    }

    fn player_indicators(self) -> impl Iterator<Item = LabeledValue> {
        let lit_player = match self {
            ControllerMarking::PlayerLights(lit_player) => Some(lit_player),
            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => None,
        };
        lit_player.into_iter().flat_map(|lit_player| {
            [
                LabeledValue::new("Player", lit_player.number.to_string()),
                LabeledValue::new("Lights", Self::led_pattern(lit_player)),
            ]
        })
    }

    fn numbering_note(self) -> Option<Section> {
        match self {
            ControllerMarking::PlayerLights(_) => Some(Section::new(
                "Player numbered by the kernel",
                SectionWidget::paragraph(
                    "Assigned in the order the controllers connected, and shown on the \
                     controller's lights. Games may number players differently, for example by \
                     who presses a button first."
                        .to_owned(),
                ),
            )),
            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => None,
        }
    }

    fn led_pattern(lit_player: &LitPlayer) -> String {
        lit_player
            .leds_lit
            .iter()
            .map(|lit| if *lit { '●' } else { '○' })
            .collect()
    }
}

pub struct ConnectedControllerIndicator<'view> {
    pub gamepad: &'view ConnectedGamepad,
    pub bindings: &'view GamepadBindingsConfig,
    pub custody: ControllerCustody,
    pub marking: ControllerMarking<'view>,
}

fn axis_label(
    first: Option<CompositorAction>,
    second: Option<CompositorAction>,
    axis_arrow: &str,
) -> Option<String> {
    let stem = |action: CompositorAction| action.short_label().trim_end_matches(DIRECTION_ARROWS);
    if let Some(first_action) = first
        && let Some(second_action) = second
        && stem(first_action) == stem(second_action)
    {
        return Some(format!("{} {axis_arrow}", stem(first_action)));
    }
    let labels: Vec<&str> = first
        .into_iter()
        .chain(second)
        .map(CompositorAction::short_label)
        .collect();
    (!labels.is_empty()).then(|| labels.join(" / "))
}

fn distinguishing_name(alias: &str, model_name: &str) -> String {
    let alias_words: Vec<&str> = alias.split_whitespace().collect();
    let model_words: Vec<&str> = model_name.split_whitespace().collect();
    let shared_trailing_words = alias_words
        .iter()
        .rev()
        .zip(model_words.iter().rev())
        .take_while(|(alias_word, model_word)| alias_word == model_word)
        .count();
    let shared_leading_words = alias_words
        .iter()
        .zip(model_words.iter())
        .take_while(|(alias_word, model_word)| alias_word == model_word)
        .count();
    let distinguishing_words = alias_words[..alias_words.len() - shared_trailing_words]
        .iter()
        .skip(shared_leading_words);
    let distinguishing = distinguishing_words.copied().collect::<Vec<_>>().join(" ");
    if distinguishing.is_empty() {
        alias.to_owned()
    } else {
        distinguishing
    }
}

fn program_name(command: &[String]) -> String {
    command
        .first()
        .map(|program| {
            Path::new(program)
                .file_name()
                .map_or_else(|| program.clone(), |name| name.display().to_string())
        })
        .unwrap_or_default()
}

fn role_label(role: ButtonRole<'_>) -> String {
    match role {
        ButtonRole::PushToTalk => "dictate".to_owned(),
        ButtonRole::PointerButton(button) => button.short_label().to_owned(),
        ButtonRole::Compositor(action) => action.short_label().to_owned(),
        ButtonRole::TypedKey(key) => key.to_owned(),
        ButtonRole::Command(command) => program_name(command),
    }
}

impl ConnectedControllerIndicator<'_> {
    fn family(&self) -> ControllerFamily {
        ControllerFamily::from(self.gamepad.vendor_id)
    }

    fn control_description(&self) -> String {
        match self.custody {
            ControllerCustody::Compositor => "the compositor, through the bindings below",
            ControllerCustody::HandedOver => {
                "the focused window; switch on compositor control to steer windows"
            }
        }
        .to_owned()
    }

    fn paired_alias(&self) -> Option<&str> {
        match &self.gamepad.origin {
            GamepadOrigin::Physical(PhysicalGamepadLink {
                identity: ControllerIdentity::Addressed { alias, .. },
                ..
            }) if *alias != self.gamepad.name => Some(alias),
            GamepadOrigin::Physical(_) | GamepadOrigin::Virtual => None,
        }
    }

    fn physical_link(&self) -> Option<&PhysicalGamepadLink> {
        match &self.gamepad.origin {
            GamepadOrigin::Physical(link) => Some(link),
            GamepadOrigin::Virtual => None,
        }
    }

    fn identity_section(&self) -> Section {
        let named = self.paired_alias().map_or_else(
            || vec![LabeledValue::new("Controller", self.gamepad.name.clone())],
            |alias| {
                vec![
                    LabeledValue::new("Controller", alias),
                    LabeledValue::new("Model", self.gamepad.name.clone()),
                ]
            },
        );
        Section::new(
            "Identity",
            dictionary_table(
                named
                    .into_iter()
                    .chain(self.physical_link().into_iter().flat_map(connection_rows))
                    .chain(self.marking.player_indicators()),
            ),
        )
    }

    fn bindings_section(&self) -> Section {
        let shared_stick = (self.bindings.stick_sharing() == StickSharing::Shared).then(|| {
            LabeledValue::new("Sticks", "navigation and pointer share one stick")
                .level(Severity::Warning)
        });
        Section::new(
            "Bindings",
            dictionary_table(
                [LabeledValue::new(
                    "Buttons go to",
                    self.control_description(),
                )]
                .into_iter()
                .chain(shared_stick),
            ),
        )
    }

    fn stick_callouts(&self) -> impl Iterator<Item = DiagramCallout> {
        let navigation = &self.bindings.navigation;
        let axis_labels = [
            axis_label(
                navigation.action(StickDirection::Left),
                navigation.action(StickDirection::Right),
                "↔",
            ),
            axis_label(
                navigation.action(StickDirection::Up),
                navigation.action(StickDirection::Down),
                "↕",
            ),
        ];
        let navigating = navigation.stick.into_iter().flat_map(move |stick| {
            axis_labels
                .clone()
                .into_iter()
                .flatten()
                .map(move |axis_label_text| DiagramCallout {
                    anchor: stick_anchor(stick),
                    label: axis_label_text,
                    level: Severity::Normal,
                })
        });
        let pointing = self.bindings.pointer.stick.map(|stick| DiagramCallout {
            anchor: stick_anchor(stick),
            label: "pointer".to_owned(),
            level: match self.bindings.stick_sharing() {
                StickSharing::Shared => Severity::Warning,
                StickSharing::Separate => Severity::Normal,
            },
        });
        navigating.chain(pointing)
    }

    fn button_callouts(&self) -> impl Iterator<Item = DiagramCallout> {
        let conflicting = self.bindings.conflicting_buttons();
        let claimed: Vec<ClaimedButton<'_>> = self.bindings.claimed_buttons().collect();
        claimed.into_iter().map(move |claim| DiagramCallout {
            anchor: button_anchor(claim.button),
            label: role_label(claim.role),
            level: if conflicting.contains(&claim.button) {
                Severity::Warning
            } else {
                Severity::Normal
            },
        })
    }
}

impl<'view> ConnectedControllerIndicator<'view> {
    pub fn indicator(self) -> GroupIndicator<'view> {
        let state = match self.custody {
            ControllerCustody::Compositor => StatusLook::default(),
            ControllerCustody::HandedOver => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        let label = match self.marking.alias_label(&self.gamepad.name) {
            Some(alias) if !alias.is_empty() => ReadoutLabel::Labeled(alias),
            Some(_) | None => ReadoutLabel::Unlabeled,
        };
        let ordinal = match self.marking.identity_ordinal() {
            Some(ordinal) => IdentityOrdinal::Numbered(ordinal),
            None => IdentityOrdinal::Unnumbered,
        };
        GroupIndicator::glyph_only(
            "Game controller",
            Phosphor::GameController(Weight::Regular).into(),
        )
        .with_status_look(state)
        .with_ordinal(ordinal)
        .with_label(label)
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        once(self.identity_section())
            .chain(self.marking.numbering_note())
            .chain(self.physical_link().and_then(steam_input_note))
            .chain([
                self.bindings_section(),
                Section::new(
                    "Layout",
                    controller_diagram_widget(
                        self.family().controller_model(),
                        self.stick_callouts().chain(self.button_callouts()),
                    ),
                ),
            ])
            .collect()
    }
}

pub struct ConnectedControllerRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ConnectedControllerRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
