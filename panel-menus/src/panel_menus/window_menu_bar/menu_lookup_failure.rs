use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{
        Caption, Section, SectionBody, SectionContent, shown_hover_card::HoverCard,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::desktop_windows_apps::x11_window_menu_properties::X11MenuLookupError;
use sottomano_toml_config::{Config, severity::Severity};

pub(super) const MENU_LOOKUP_NAME: &str = "Menu lookup";

const FAILED_LOOKUP_LOOK: StatusLook = StatusLook {
    severity: Severity::Critical,
    activity: Activity::Off,
};

pub struct MenuLookupFailureRow {
    pub state: IndicatorState,
}

impl MenuLookupFailureRow {
    #[must_use]
    pub fn sections(
        &self,
        lookup_failure: &X11MenuLookupError,
        config: &Config,
        clock: Clock,
    ) -> Vec<Section> {
        vec![Section::shell(
            "Error",
            lookup_failure,
            config,
            clock,
            |lookup_failure, _config, _clock| SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph(lookup_failure.to_string()),
            },
        )]
    }
}

impl PanelNode for MenuLookupFailureRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent X11MenuLookupError;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let icon_view = move || -> Element<'node, NodeStateMessage> {
            status_glyph(
                Phosphor::Warning(Weight::Regular).into(),
                FAILED_LOOKUP_LOOK,
                config.theme.font.icon_size_px,
            )
        };
        let value_view = || -> Element<'node, NodeStateMessage> {
            panel_text(&config.theme.font, "failed")
                .style(FAILED_LOOKUP_LOOK.text_style())
                .into()
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(MENU_LOOKUP_NAME)
                    .icon(move |_engagement| icon_view())
                    .value(value_view())
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view()).value(value_view()).view(
                &self.state,
                parent_state,
                config,
            ),
            DrawPlacement::Handle(_) => value_view(),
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

impl CardedNode for MenuLookupFailureRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(MENU_LOOKUP_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.sections(from_parent, config, clock))
    }
}
