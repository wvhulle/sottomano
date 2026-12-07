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

use super::LoginSessionReadings;
use crate::group_indicators::node_tree::{
    HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, PlacedReading,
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

impl AccountRow {}

impl PanelNode for AccountRow {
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
                if identity.user.is_empty() {
                    Space::new().into()
                } else {
                    panel_text(&config.theme.font, identity.user.clone()).into()
                }
            })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, NodeStateMessage> {
            IconGlyph::from(Phosphor::User(Weight::Regular))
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

impl HoverCarded for AccountRow {
    type CardInput<'input> = PlacedReading<'input, LoginSessionReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(ACCOUNT_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = { readings.identity.sections_described_by(account_sections) };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
