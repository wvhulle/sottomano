use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::Config;

use super::{super::ControllerRowFromParent, ConnectedController};

pub const CONNECTED_CONTROLLER_NAME: &str = "Game controller";

pub struct ConnectedControllerRow {
    pub state: IndicatorState,
}

impl ConnectedControllerRow {
    pub fn sections(
        connected: &ConnectedController<'_>,
        config: &Config,
        clock: Clock,
    ) -> Vec<Section> {
        connected.sections(config, clock)
    }

    pub fn icon_view<'node>(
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
        let connected = from_parent.connected_controller(config);
        let look = connected.status_look();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| {
                        Self::icon_view(
                            config,
                            &from_parent.connected_controller(config),
                            look.engaged_as(engagement),
                        )
                    })
                    .value(Self::value_view(config, &connected))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(Self::icon_view(config, &connected, look))
                .value(Self::value_view(config, &connected))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(config, &connected),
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

impl CardedNode for ConnectedControllerRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(CONNECTED_CONTROLLER_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(ConnectedControllerRow::sections(
                &from_parent.connected_controller(config),
                config,
                clock,
            ))
    }
}
