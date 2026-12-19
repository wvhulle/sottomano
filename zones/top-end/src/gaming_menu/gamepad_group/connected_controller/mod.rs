use std::{iter::once, path::Path};

use gamepad_steer_client::{
    connected_gamepads::{
        ConnectedGamepad, ControllerIdentity, GamepadOrigin, PhysicalGamepadLink,
    },
    gamepad_bindings::{
        ButtonRole, ClaimedButton, CompositorAction, GamepadBindingsConfig, StickDirection,
        StickSharing,
    },
    player_indicators::LitPlayer,
};
use sottomano_panel_nodes::gamepad_roster::GamepadRoster;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            hover_card_figure_payloads::{DiagramCallout, controller_diagram_widget},
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::ShellSource;
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    ControllerCustody,
    controller_button_labels::ControllerFamily,
    diagram_anchor_mapping::{button_anchor, stick_anchor},
    steam_input_route::{connection_rows, steam_input_note},
};

mod connected_controller_row;

pub use self::connected_controller_row::{CONNECTED_CONTROLLER_NAME, ConnectedControllerRow};

const DIRECTION_ARROWS: &[char] = &['←', '→', '↑', '↓', ' '];

#[derive(Debug, Clone, Copy)]
pub enum ControllerMarking<'snapshot> {
    PlayerLights(&'snapshot LitPlayer),
    PairedAlias(&'snapshot str),
    IconOnly,
}

impl ControllerMarking<'_> {
    pub(super) fn identity_ordinal(self) -> Option<u8> {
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
            ControllerMarking::PlayerLights(_) => Some(Section::note(
                "Player numbered by the kernel",
                "Assigned in the order the controllers connected, and shown on the controller's \
                 lights. Games may number players differently, for example by who presses a \
                 button first.",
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

impl ShellSource for ConnectedController<'_> {}

pub struct ConnectedController<'view> {
    pub roster: &'view LatestSourceValue<GamepadRoster>,
    pub gamepad: &'view ConnectedGamepad,
    pub bindings: &'view GamepadBindingsConfig,
    pub custody: ControllerCustody,
    pub marking: ControllerMarking<'view>,
}

fn axis_label(bound_actions: &[CompositorAction], axis_arrow: &str) -> Option<String> {
    let stem = |action: CompositorAction| action.short_label().trim_end_matches(DIRECTION_ARROWS);
    if let [first_action, second_action] = bound_actions
        && stem(*first_action) == stem(*second_action)
    {
        return Some(format!("{} {axis_arrow}", stem(*first_action)));
    }
    let labels: Vec<&str> = bound_actions
        .iter()
        .copied()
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

impl ConnectedController<'_> {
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

    fn identity_section(&self) -> SectionBody {
        let named = self.paired_alias().map_or_else(
            || vec![LabeledValue::new("Controller", self.gamepad.name.clone())],
            |alias| {
                vec![
                    LabeledValue::new("Controller", alias),
                    LabeledValue::new("Model", self.gamepad.name.clone()),
                ]
            },
        );
        SectionBody::from(dictionary_table(
            named
                .into_iter()
                .chain(self.physical_link().into_iter().flat_map(connection_rows))
                .chain(self.marking.player_indicators()),
        ))
    }

    fn bindings_section(&self) -> SectionBody {
        let shared_stick = (self.bindings.stick_sharing() == StickSharing::Shared).then(|| {
            LabeledValue::new("Sticks", "navigation and pointer share one stick")
                .level(Severity::Warning)
        });
        SectionBody::from(dictionary_table(
            [LabeledValue::new(
                "Buttons go to",
                self.control_description(),
            )]
            .into_iter()
            .chain(shared_stick),
        ))
    }

    fn stick_callouts(&self) -> impl Iterator<Item = DiagramCallout> {
        let navigation = &self.bindings.navigation;
        let axis_labels = [
            axis_label(
                &navigation
                    .action(StickDirection::Left)
                    .into_iter()
                    .chain(navigation.action(StickDirection::Right))
                    .collect::<Vec<_>>(),
                "↔",
            ),
            axis_label(
                &navigation
                    .action(StickDirection::Up)
                    .into_iter()
                    .chain(navigation.action(StickDirection::Down))
                    .collect::<Vec<_>>(),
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

impl ConnectedController<'_> {
    pub(super) fn status_look(&self) -> StatusLook {
        match self.custody {
            ControllerCustody::Compositor => StatusLook::default(),
            ControllerCustody::HandedOver => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    pub(super) fn alias_text(&self) -> Option<String> {
        self.marking
            .alias_label(&self.gamepad.name)
            .filter(|alias| !alias.is_empty())
    }

    pub fn sections(&self, config: &Config, clock: Clock) -> Vec<Section> {
        once(
            self.roster
                .titled_section("Identity", |_| self.identity_section()),
        )
        .chain(self.marking.numbering_note())
        .chain(self.physical_link().and_then(steam_input_note))
        .chain([
            Section::shell(
                "Bindings",
                self,
                config,
                clock,
                |controller, _config, _clock| controller.bindings_section(),
            ),
            Section::shell(
                "Layout",
                self,
                config,
                clock,
                |controller, _config, _clock| SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Drawn(controller_diagram_widget(
                        controller.family().controller_model(),
                        controller
                            .stick_callouts()
                            .chain(controller.button_callouts()),
                    )),
                },
            ),
        ])
        .collect()
    }
}
