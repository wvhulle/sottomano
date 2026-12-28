use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeValue, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_keys::login_session_indicators::LoginSessionIndicatorKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::login_session_presence::logind_session_facts::{
    HardwareSeat, SessionConsole, VirtualTerminal,
};
use sottomano_toml_config::Config;

use super::{LoginSessionGroup, LoginSessionInput, LoginSessionReading};

fn hardware_seat_section(hardware_seat: &HardwareSeat) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned("The screen, keyboard and mouse this login owns.".into()),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("Hardware seat", hardware_seat.seat.clone()),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Multiseat".to_owned(),
                    url: "https://wiki.archlinux.org/title/Multiseat".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ])),
    }
}

fn session_console_section(session_console: SessionConsole) -> SectionBody {
    let VirtualTerminal::Console(console) = session_console.virtual_terminal else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("this login has no virtual console".into()),
        };
    };
    SectionBody {
        caption: Caption::Captioned(
            "The text terminal this login started on; the compositor took it over.".into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("Virtual console", format!("tty{console}")),
            LabeledValue::new("Switch with", format!("Ctrl+Alt+F{console}")),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Linux console".to_owned(),
                    url: "https://wiki.archlinux.org/title/Linux_console".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ])),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeatIndicatorSection {
    HardwareSeat,
    VirtualConsole,
}

pub struct SeatIndicator {
    pub state: ChildState,
    pub sections: BTreeMap<SeatIndicatorSection, SectionNode<SeatIndicator>>,
}

impl Default for SeatIndicator {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    SeatIndicatorSection::HardwareSeat,
                    SectionNode::<SeatIndicator>::listed(
                        "Hardware seat",
                        |_node, input, _config, _clock| {
                            input.identity.titled_section("Hardware seat", |identity| {
                                hardware_seat_section(&HardwareSeat::from(identity))
                            })
                        },
                    ),
                ),
                (
                    SeatIndicatorSection::VirtualConsole,
                    SectionNode::<SeatIndicator>::listed(
                        "Virtual console",
                        |_node, input, _config, _clock| {
                            input
                                .identity
                                .titled_section("Virtual console", |identity| {
                                    session_console_section(SessionConsole::from(identity))
                                })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for SeatIndicator {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        LoginSessionIndicatorKey::Seat.fmt(formatter)
    }
}

impl Index<SeatIndicatorSection> for SeatIndicator {
    type Output = SectionNode<SeatIndicator>;

    fn index(&self, section: SeatIndicatorSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for SeatIndicator {
    type ChildKey = SeatIndicatorSection;
    type Child = SectionNode<SeatIndicator>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = LoginSessionInput<'parent>;
    type Message = LoginSessionReading;

    fn child_keys(&self) -> impl Iterator<Item = SeatIndicatorSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<LoginSessionGroup> for SeatIndicator {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: LoginSessionInput<'_>, _clock: Clock) -> Presence {
        input.identity_presence()
    }

    fn icon<'node>(
        &'node self,
        _input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, LoginSessionReading> {
        IconGlyph::from(Phosphor::Keyboard(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: LoginSessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, LoginSessionReading> {
        ControlledValue::Uncontrolled(NodeValue::from(input.identity).view(config, |identity| {
            let seat_text = match identity.virtual_terminal {
                VirtualTerminal::Console(console) => format!("tty{console}"),
                VirtualTerminal::NoConsole => identity.seat.clone(),
            };
            if seat_text.is_empty() {
                Space::new().into()
            } else {
                panel_text(&config.theme.font, seat_text).into()
            }
        }))
    }
}
