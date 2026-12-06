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
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::network_connectivity::modem_manager_mobile::BearerTraffic;
use sottomano_toml_config::Config;

use super::mobile_modem::{MobileModemReadings, ModemRowInput};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode, Presence,
};

pub(super) const MOBILE_DATA_NAME: &str = "Mobile data";

pub struct ModemData {
    pub state: IndicatorState,
}

impl ModemData {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(MOBILE_DATA_NAME)
    }

    pub fn presence(&self, readings: &MobileModemReadings) -> Presence {
        match readings.modem.traffic {
            BearerTraffic::Counted { .. } => Presence::Listed,
            BearerTraffic::Uncounted => Presence::Unlisted,
        }
    }

    pub fn sections(&self, readings: &MobileModemReadings) -> Vec<Section> {
        let transferred = match readings.modem.traffic {
            BearerTraffic::Counted { received, sent } => vec![
                LabeledValue::new("Received (RX)", Quantity::size(received)),
                LabeledValue::new("Sent (TX)", Quantity::size(sent)),
            ],
            BearerTraffic::Uncounted => Vec::new(),
        };
        vec![Section::new("Transferred", dictionary_table(transferred))]
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::ArrowsDownUp(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for ModemData {
    type Message = NodeStateMessage;
    type Input<'input> = ModemRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ModemRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                PanelItem::new(self.icon_view(config)).view(&self.state, config)
            }
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}
