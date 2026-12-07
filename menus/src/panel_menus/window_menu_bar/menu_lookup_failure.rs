use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget, hover_card_source_delivery::HoverCard},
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

use crate::group_indicators::node_tree::{
    CardedNode, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
    PlacedReading,
};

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
    pub fn sections(&self, lookup_failure: &X11MenuLookupError) -> Vec<Section> {
        vec![Section::new(
            "Error",
            SectionWidget::paragraph(lookup_failure.to_string()),
        )]
    }
}

impl PanelNode for MenuLookupFailureRow {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, X11MenuLookupError>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, X11MenuLookupError>,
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
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(MENU_LOOKUP_NAME)
                    .icon(move |_engagement| icon_view())
                    .value(value_view())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view())
                .value(value_view())
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(),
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

impl CardedNode for MenuLookupFailureRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(MENU_LOOKUP_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input)
            .hover_card(self.sections(input.reading))
    }
}
