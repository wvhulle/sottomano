use corredo::popovers::{MenuRow, MenuRowContent};
use gamepad_steer_proxy::controller_family::ControllerFamily;
use iced::{Element, widget::Space};
use iced_controller_diagram::{ArtworkLoadError, ControllerArtwork};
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
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::Config;

use super::{
    super::{ControllerRowFromParent, controller_marking_labels::ControllerMarkingLabels},
    ConnectedController,
};

pub const CONNECTED_CONTROLLER_NAME: &str = "Game controller";

pub struct ConnectedControllerRow<Family> {
    pub state: IndicatorState,
    pub family: Family,
    pub artwork: Result<ControllerArtwork, ArtworkLoadError>,
}

impl<Family: ControllerFamily> ConnectedControllerRow<Family> {
    pub fn connected_controller<'node>(
        &'node self,
        from_parent: ControllerRowFromParent<'node>,
    ) -> ConnectedController<'node, Family> {
        ConnectedController {
            controllers: &from_parent.gamepad_state.controllers,
            gamepad: from_parent.gamepad,
            bindings: from_parent.bindings,
            custody: from_parent
                .gamepad_state
                .controller_custody(from_parent.link),
            marking: from_parent.marking,
            family: &self.family,
            artwork: &self.artwork,
        }
    }

    pub fn icon_view<'node>(
        config: &Config,
        connected: &ConnectedController<'_, Family>,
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
        connected: &ConnectedController<'_, Family>,
    ) -> Element<'node, NodeStateMessage> {
        match connected.alias_text() {
            Some(alias) => panel_text(&config.theme.font, alias).into(),
            None => Space::new().into(),
        }
    }
}

impl<Family: ControllerFamily> PanelNode for ConnectedControllerRow<Family> {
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
        let connected = self.connected_controller(from_parent);
        let look = connected.status_look();
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| {
                        Self::icon_view(
                            config,
                            &self.connected_controller(from_parent),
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

impl<Family: ControllerFamily> CardedNode for ConnectedControllerRow<Family> {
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
        self.gestures(config, from_parent).hover_card(
            self.connected_controller(from_parent)
                .sections(config, clock),
        )
    }
}
