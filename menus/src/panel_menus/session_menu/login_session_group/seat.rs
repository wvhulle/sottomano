use std::borrow::Cow;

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
};
use sottomano_system_readings::login_session_presence::logind_session_facts::VirtualTerminal;
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct SeatIndicator<'view> {
    pub seat: &'view str,
    pub virtual_terminal: VirtualTerminal,
}

impl SeatIndicator<'_> {
    pub fn hover_card(&self) -> Vec<Section> {
        let seat = Section::new(
            SectionTitle::captioned(
                "Hardware seat in use",
                "The screen, keyboard and mouse this login owns.",
            ),
            dictionary_table([
                LabeledValue::new("Hardware seat", self.seat.to_owned()),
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
        let VirtualTerminal::Console(console) = self.virtual_terminal else {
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
}

impl<'model> PanelNode<'model> for SeatIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Seat"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Keyboard(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for SeatIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label_text = match self.virtual_terminal {
            VirtualTerminal::Console(console) => format!("tty{console}"),
            VirtualTerminal::NoConsole => self.seat.to_owned(),
        };
        let label = if label_text.is_empty() {
            ReadoutLabel::Unlabeled
        } else {
            ReadoutLabel::Labeled(label_text)
        };
        IndicatorReadout {
            label,
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
