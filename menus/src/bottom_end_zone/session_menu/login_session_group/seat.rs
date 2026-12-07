use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::login_session_presence::logind_session_facts::{
    SessionIdentity, VirtualTerminal,
};
use sottomano_toml_config::Config;

use super::LoginSessionReadings;
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, PlacedReading,
};

pub(super) const SEAT_NAME: &str = "Seat";

fn seat_sections(identity: &SessionIdentity) -> Vec<Section> {
    let seat = Section::new(
        SectionTitle::captioned(
            "Hardware seat in use",
            "The screen, keyboard and mouse this login owns.",
        ),
        dictionary_table([
            LabeledValue::new("Hardware seat", identity.seat.clone()),
            LabeledValue::new(
                "Wiki",
                ValueCell::BrandedLink {
                    label: "Multiseat".to_owned(),
                    url: "https://wiki.archlinux.org/title/Multiseat".to_owned(),
                    glyph: SimpleIcon::ArchLinux.into(),
                },
            ),
        ]),
    );
    let VirtualTerminal::Console(console) = identity.virtual_terminal else {
        return vec![seat];
    };
    vec![
        seat,
        Section::new(
            SectionTitle::captioned(
                "Virtual console this login started on",
                "The text terminal this login started on; the compositor took it over.",
            ),
            dictionary_table([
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
            ]),
        ),
    ]
}

pub struct SeatRow {
    pub state: IndicatorState,
}

impl SeatRow {}

impl PanelNode for SeatRow {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, LoginSessionReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, LoginSessionReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node LoginSessionReadings,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(&readings.identity).view(config, |identity| {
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

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for SeatRow {
    type CardInput<'input> = PlacedReading<'input, LoginSessionReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(SEAT_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = { readings.identity.sections_described_by(seat_sections) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
