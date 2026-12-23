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
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::login_session_presence::logind_session_facts::{
    SessionIdentity, SessionIdentitySource,
};
use sottomano_toml_config::Config;

pub(super) const ACCOUNT_NAME: &str = "Account";

fn account_section(identity: &SessionIdentity) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The user this session runs as; everything above runs with its permissions.".into(),
        ),
        content: SectionContent::Table(dictionary_table([
            LabeledValue::new("User", identity.user.clone()),
            LabeledValue::new("User id", identity.uid.to_string()),
        ])),
    }
}

pub struct AccountRow {
    pub state: IndicatorState,
}

impl PanelNode for AccountRow {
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

impl CardedNode for AccountRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(ACCOUNT_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let session_identity = from_parent;
        let sections = { session_identity.section(account_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
