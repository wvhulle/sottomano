use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBadge, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        evdev_gamepad_devices::{GamepadTransport, InputRoute, PhysicalGamepadLink},
        steam_input_facts::{RadioReading, SteamInputFacts},
    },
    steam_client_files::steam_log_lines::controller_log_lines::RadioSignalSample,
};
use sottomano_toml_config::Config;

use super::ControllerRowFromParent;

pub(super) const STEAM_RADIO_NAME: &str = "Controller radio";

const STRONG_SIGNAL_DBM: i16 = -60;
const MEDIUM_SIGNAL_DBM: i16 = -75;

pub struct SteamRadio {
    pub signal: RadioSignalSample,
}

impl SteamRadio {
    fn glyph(&self) -> Phosphor {
        if self.signal.rssi_dbm >= STRONG_SIGNAL_DBM {
            Phosphor::CellSignalHigh(Weight::Regular)
        } else if self.signal.rssi_dbm >= MEDIUM_SIGNAL_DBM {
            Phosphor::CellSignalMedium(Weight::Regular)
        } else {
            Phosphor::CellSignalLow(Weight::Regular)
        }
    }

    fn status_look(&self) -> StatusLook {
        StatusLook::default()
    }

    fn label(&self) -> Option<String> {
        Some(format!("{} dBm", self.signal.rssi_dbm))
    }
}

impl From<&SteamRadio> for SectionBody {
    fn from(steam_radio: &SteamRadio) -> Self {
        SectionBody {
            caption: Caption::Captioned(
                "Read from the link reports in Steam's controller log.".into(),
            ),
            content: SectionContent::Table(dictionary_table([
                LabeledValue::new("Signal", format!("{} dBm", steam_radio.signal.rssi_dbm)),
                LabeledValue::new("Channel", steam_radio.signal.channel.to_string()),
            ])),
        }
    }
}

impl SteamRadio {
    pub(super) fn measured(link: &PhysicalGamepadLink) -> Option<Self> {
        if matches!(link.transport, GamepadTransport::Bluetooth { .. }) {
            return None;
        }
        let InputRoute::SteamInput(SteamInputFacts {
            radio: RadioReading::Measured(signal),
            ..
        }) = link.input_route
        else {
            return None;
        };
        Some(SteamRadio { signal })
    }
}

pub struct SteamRadioRow {
    pub state: IndicatorState,
}

impl SteamRadioRow {}

impl PanelNode for SteamRadioRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ControllerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let Some(shown) = SteamRadio::measured(from_parent.link) else {
            return Space::new().into();
        };
        let glyph = shown.glyph();
        let look = shown.status_look();
        let label = shown.label();
        let icon_size_px = config.theme.font.icon_size_px;
        let value = move || -> Element<'node, NodeStateMessage> {
            match label.clone() {
                Some(label) => panel_text(&config.theme.font, label)
                    .style(look.text_style())
                    .into(),
                None => Space::new().into(),
            }
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let menu_row = MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            status_glyph(
                                IconGlyph::from(glyph),
                                look.engaged_as(engagement),
                                icon_size_px,
                            )
                        })
                        .value(value())
                        .toggles(self.state.toggles(config, parent_state)),
                );
                menu_row.view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => {
                PanelItem::new(status_glyph(IconGlyph::from(glyph), look, icon_size_px))
                    .value(value())
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => value(),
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

impl CardedNode for SteamRadioRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(STEAM_RADIO_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            SteamRadio::measured(from_parent.link).map(|radio| Section {
                title: "Radio link to the Puck",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(&radio),
            })
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
