use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::Config;

use super::{super::ControllerRowInput, ConnectedController};
use crate::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode},
};

pub const CONNECTED_CONTROLLER_NAME: &str = "Game controller";

pub struct ConnectedControllerRow {
    pub state: IndicatorState,
}

impl ConnectedControllerRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(CONNECTED_CONTROLLER_NAME)
    }

    pub fn sections(&self, connected: &ConnectedController<'_>) -> Vec<Section> {
        connected.hover_card()
    }

    pub fn icon_view<'node>(
        &self,
        config: &Config,
        connected: &ConnectedController<'_>,
        look: StatusLook,
    ) -> Element<'node, NodeStateMessage> {
        let glyph = status_glyph(
            IconGlyph::from(Phosphor::GameController(Weight::Regular)),
            look,
            config.theme.font.icon_size_px,
        );
        match connected.marking.identity_ordinal() {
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

    pub fn value_view<'node>(
        &self,
        config: &Config,
        connected: &ConnectedController<'_>,
    ) -> Element<'node, NodeStateMessage> {
        match connected.alias_text() {
            Some(alias) => panel_text(&config.theme.font, alias).into(),
            None => Space::new().into(),
        }
    }
}

impl PanelNode for ConnectedControllerRow {
    type Message = NodeStateMessage;
    type Input<'input> = ControllerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ControllerRowInput<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let connected = input.connected_controller(config);
        let look = connected.status_look();
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| {
                        self.icon_view(
                            config,
                            &input.connected_controller(config),
                            look.engaged_as(engagement),
                        )
                    })
                    .value(self.value_view(config, &connected))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, &connected, look))
                .value(self.value_view(config, &connected))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, &connected),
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
