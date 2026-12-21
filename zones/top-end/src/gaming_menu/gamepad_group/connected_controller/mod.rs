use std::iter::once;

use gamepad_steer_proxy::{
    connected_gamepads::ConnectedGamepad,
    controller_family::ControllerFamily,
    gamepad_bindings::{
        ClaimedButton, GamepadBindingsConfig, GamepadControl, StickAxis, StickSharing,
    },
    player_indicators::ControllerMarking,
};
use iced_controller_diagram::{ArtworkLoadError, ControllerArtwork};
use sottomano_panel_nodes::gamepad_steer_properties::ConnectedControllers;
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
    ControllerCustody, controller_marking_labels::ControllerMarkingLabels,
    steam_input_route::connection_rows,
};

mod connected_controller_row;

pub use self::connected_controller_row::{CONNECTED_CONTROLLER_NAME, ConnectedControllerRow};

impl<Family> ShellSource for ConnectedController<'_, Family> {}

pub struct ConnectedController<'view, Family> {
    pub controllers: &'view LatestSourceValue<ConnectedControllers>,
    pub gamepad: &'view ConnectedGamepad,
    pub bindings: &'view GamepadBindingsConfig,
    pub custody: ControllerCustody,
    pub marking: ControllerMarking<'view>,
    pub family: &'view Family,
    pub artwork: &'view Result<ControllerArtwork, ArtworkLoadError>,
}

impl<Family: ControllerFamily> ConnectedController<'_, Family> {
    fn control_description(&self) -> String {
        match self.custody {
            ControllerCustody::Compositor => "the compositor, through the bindings below",
            ControllerCustody::HandedOver => {
                "the focused window; switch on compositor control to steer windows"
            }
        }
        .to_owned()
    }

    fn identity_section(&self) -> SectionBody {
        let named = self.gamepad.paired_alias().map_or_else(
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
                .chain(
                    self.gamepad
                        .physical_link()
                        .into_iter()
                        .flat_map(connection_rows),
                )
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
            navigation.axis_label(StickAxis::Horizontal),
            navigation.axis_label(StickAxis::Vertical),
        ];
        let navigating = navigation.stick.into_iter().flat_map(move |stick| {
            axis_labels
                .clone()
                .into_iter()
                .flatten()
                .map(move |axis_label_text| DiagramCallout {
                    position: self.family.control_position(GamepadControl::from(stick)),
                    label: axis_label_text,
                    level: Severity::Normal,
                })
        });
        let pointing = self.bindings.pointer.stick.map(|stick| DiagramCallout {
            position: self.family.control_position(GamepadControl::from(stick)),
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
            position: self
                .family
                .control_position(GamepadControl::from(claim.button)),
            label: claim.role.short_label(),
            level: if conflicting.contains(&claim.button) {
                Severity::Warning
            } else {
                Severity::Normal
            },
        })
    }

    fn layout_section(&self, config: &Config, clock: Clock) -> Section {
        match self.artwork {
            Ok(artwork) => Section::shell(
                "Layout",
                &ControllerLayoutDiagram {
                    controller: self,
                    artwork,
                },
                config,
                clock,
                |diagram, _config, _clock| diagram.drawn_body(),
            ),
            Err(load_error) => Section::failed_source("Layout", load_error.to_string()),
        }
    }
}

struct ControllerLayoutDiagram<'view, Family> {
    controller: &'view ConnectedController<'view, Family>,
    artwork: &'view ControllerArtwork,
}

impl<Family> ShellSource for ControllerLayoutDiagram<'_, Family> {}

impl<Family: ControllerFamily> ControllerLayoutDiagram<'_, Family> {
    fn drawn_body(&self) -> SectionBody {
        SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Drawn(controller_diagram_widget(
                self.artwork.clone(),
                self.controller
                    .stick_callouts()
                    .chain(self.controller.button_callouts()),
            )),
        }
    }
}

impl<Family: ControllerFamily> ConnectedController<'_, Family> {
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
            self.controllers
                .titled_section("Identity", |_| self.identity_section()),
        )
        .chain(self.marking.numbering_note().map(Section::from))
        .chain(
            self.gamepad
                .physical_link()
                .and_then(|link| link.input_route.note())
                .map(Section::from),
        )
        .chain([
            Section::shell(
                "Bindings",
                self,
                config,
                clock,
                |controller, _config, _clock| controller.bindings_section(),
            ),
            self.layout_section(config, clock),
        ])
        .collect()
    }
}
