use std::iter::once;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::login_session_presence::logind_session_facts::{
    HardwareSeat, SessionConsole, SessionIdentitySource, VirtualTerminal,
};
use sottomano_toml_config::Config;

pub(super) const SEAT_NAME: &str = "Seat";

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

pub struct SeatRow {
    pub state: IndicatorState,
}

impl PanelNode for SeatRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<SessionIdentitySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            session_identity: &'node LatestSourceValue<SessionIdentitySource>,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(session_identity).view(config, |identity| {
                let seat_text = match identity.virtual_terminal {
                    VirtualTerminal::Console(console) => format!("tty{console}"),
                    VirtualTerminal::NoConsole => identity.seat.clone(),
                };
                if seat_text.is_empty() {
                    Space::new().into()
                } else {
                    panel_text(&config.theme.font, seat_text).into()
                }
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::Keyboard(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for SeatRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(SEAT_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let session_identity = from_parent;
        self.gestures(config, from_parent).hover_card(
            once(
                session_identity.titled_section("Hardware seat", |identity_value| {
                    hardware_seat_section(&HardwareSeat::from(identity_value))
                }),
            )
            .chain(once(
                session_identity.titled_section("Virtual console", |identity_value| {
                    session_console_section(SessionConsole::from(identity_value))
                }),
            )),
        )
    }
}
