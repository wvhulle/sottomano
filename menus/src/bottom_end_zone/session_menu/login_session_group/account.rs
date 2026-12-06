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
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::login_session_presence::logind_session_facts::SessionIdentity;
use sottomano_toml_config::Config;

use super::{LoginRowInput, LoginSessionReadings};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeAction, NodePlace, NodeStateMessage, NodeValue, PanelItem, PanelNode,
};

pub(super) const ACCOUNT_NAME: &str = "Account";

fn account_sections(identity: &SessionIdentity) -> Vec<Section> {
    vec![Section::new(
        SectionTitle::captioned(
            "Account this session runs as",
            "The user this session runs as; everything above runs with its permissions.",
        ),
        dictionary_table([
            LabeledValue::new("User", identity.user.clone()),
            LabeledValue::new("User id", identity.uid.to_string()),
        ]),
    )]
}

pub struct AccountRow {
    pub state: IndicatorState,
}

impl AccountRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(ACCOUNT_NAME)
    }

    pub fn sections(&self, readings: &LoginSessionReadings) -> Vec<Section> {
        readings.identity.sections_described_by(account_sections)
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, NodeStateMessage> {
        IconGlyph::from(Phosphor::User(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node LoginSessionReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.identity).view(config, |identity| {
            if identity.user.is_empty() {
                Space::new().into()
            } else {
                panel_text(&config.theme.font, identity.user.clone()).into()
            }
        })
    }
}

impl PanelNode for AccountRow {
    type Message = NodeStateMessage;
    type Input<'input> = LoginRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: LoginRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config, input.readings))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config, input.readings))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.readings),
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
