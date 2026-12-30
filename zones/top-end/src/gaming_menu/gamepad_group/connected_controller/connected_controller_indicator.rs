use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use gamepad_steer_proxy::{
    connected_gamepads::InputRoute, controller_family::ControllerFamily,
    player_indicators::ControllerMarking,
};
use iced::Element;
use iced_controller_diagram::{ArtworkLoadError, ControllerArtwork};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::Config;

use super::{
    super::{
        ControllerGroup, ControllerIndicatorMessage, ControllerInput,
        controller_marking_labels::ControllerMarkingLabels,
    },
    ConnectedController,
};

pub struct ConnectedControllerIndicator<Family: ControllerFamily> {
    pub state: ChildState,
    pub family: Family,
    pub artwork: Result<ControllerArtwork, ArtworkLoadError>,
    pub sections:
        BTreeMap<ConnectedControllerSection, SectionNode<ConnectedControllerIndicator<Family>>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConnectedControllerSection {
    Identity,
    PlayerNumbering,
    HeldBySteam,
    Bindings,
    Layout,
}

impl<Family: ControllerFamily> From<Family> for ConnectedControllerIndicator<Family> {
    fn from(family: Family) -> Self {
        Self {
            state: ChildState::default(),
            artwork: ControllerArtwork::loaded(family.front_artwork_path()),
            family,
            sections: BTreeMap::from([
                (
                    ConnectedControllerSection::Identity,
                    SectionNode::<Self>::listed("Identity", |node, input, _config, _clock| {
                        input
                            .gamepad_state
                            .controllers
                            .titled_section("Identity", |_| {
                                node.connected_controller(input).identity_section()
                            })
                    }),
                ),
                (
                    ConnectedControllerSection::PlayerNumbering,
                    SectionNode {
                        title: "Player numbered by the kernel",
                        presence: |_node: &Self, input| match input.marking {
                            ControllerMarking::PlayerLights(_) => Presence::Listed,
                            ControllerMarking::PairedAlias(_) | ControllerMarking::IconOnly => {
                                Presence::Unlisted
                            }
                        },
                        draw: |_node, input, _config, _clock| match input.marking.numbering_note() {
                            Some(note) => Section::from(note),
                            None => Section::note(
                                "Player numbered by the kernel",
                                "the controller has no player lights",
                            ),
                        },
                    },
                ),
                (
                    ConnectedControllerSection::HeldBySteam,
                    SectionNode {
                        title: "Held by Steam",
                        presence: |_node: &Self, input| match input.link.input_route {
                            InputRoute::SteamInput(_) => Presence::Listed,
                            InputRoute::Kernel => Presence::Unlisted,
                        },
                        draw: |_node, input, _config, _clock| match input.link.input_route.note() {
                            Some(note) => Section::from(note),
                            None => Section::note(
                                "Held by Steam",
                                "the kernel driver reads the controller",
                            ),
                        },
                    },
                ),
                (
                    ConnectedControllerSection::Bindings,
                    SectionNode::<Self>::listed("Bindings", |node, input, config, clock| {
                        Section::shell(
                            "Bindings",
                            &node.connected_controller(input),
                            config,
                            clock,
                            |controller, _config, _clock| controller.bindings_section(),
                        )
                    }),
                ),
                (
                    ConnectedControllerSection::Layout,
                    SectionNode::<Self>::listed("Layout", |node, input, config, clock| {
                        node.connected_controller(input)
                            .layout_section(config, clock)
                    }),
                ),
            ]),
        }
    }
}

impl<Family: ControllerFamily> ConnectedControllerIndicator<Family> {
    fn connected_controller<'node>(
        &'node self,
        input: ControllerInput<'node>,
    ) -> ConnectedController<'node, Family> {
        ConnectedController {
            gamepad: input.gamepad,
            bindings: input.bindings,
            custody: input.custody(),
            marking: input.marking,
            family: &self.family,
            artwork: &self.artwork,
        }
    }
}

impl<Family: ControllerFamily> Display for ConnectedControllerIndicator<Family> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::Connected.fmt(formatter)
    }
}

impl<Family: ControllerFamily> Index<ConnectedControllerSection>
    for ConnectedControllerIndicator<Family>
{
    type Output = SectionNode<ConnectedControllerIndicator<Family>>;

    fn index(&self, section: ConnectedControllerSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl<Family: ControllerFamily> PanelNode for ConnectedControllerIndicator<Family> {
    type ChildKey = ConnectedControllerSection;
    type Child = SectionNode<ConnectedControllerIndicator<Family>>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ConnectedControllerSection> {
        self.sections.keys().copied()
    }
}

impl<Family: ControllerFamily> IndicatorNode<ControllerGroup>
    for ConnectedControllerIndicator<Family>
{
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::GameController(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        let glyph = status_glyph(
            self.node_glyph(),
            self.connected_controller(input).status_look(),
            config.theme.font.icon_size_px,
        );
        match input.marking.identity_ordinal() {
            Some(ordinal) => superscripted(
                config,
                glyph,
                ordinal.to_string(),
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            ),
            None => glyph,
        }
    }
    fn value<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        match self.connected_controller(input).alias_text() {
            Some(alias) => {
                ControlledValue::Uncontrolled(panel_text(&config.theme.font, alias).into())
            }
            None => ControlledValue::Absent,
        }
    }
}
