use std::{iter::once, sync::Arc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    login_session_presence::logind_session_facts::SessionIdentitySource,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    systemd_units_journal::{
        SystemdTimestamp,
        graphical_session_target::{GraphicalSessionTarget, GraphicalSessionTargetSource},
    },
};
use sottomano_toml_config::Config;

pub(super) const DESKTOP_SERVICES_NAME: &str = "Desktop services";

fn desktop_services_section() -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The panel, notifications and other services that need a running compositor.".into(),
        ),
        content: SectionContent::Table(dictionary_table([LabeledValue::new(
            "Started by",
            "systemd --user",
        )])),
    }
}

fn graphical_session_target_section(
    graphical_session_target: &GraphicalSessionTarget,
) -> SectionBody {
    let mut entries = vec![LabeledValue::new(
        "State",
        graphical_session_target.state.clone(),
    )];
    if let SystemdTimestamp::At(at) = graphical_session_target.reached_at {
        entries.push(LabeledValue::new(
            "Ready since",
            ValueCell::Time {
                at,
                format: LocalizedTimeFormat::DateAndTime,
            },
        ));
    }
    SectionBody {
        caption: Caption::Captioned(
            "graphical-session.target is reached once the compositor is ready for services.".into(),
        ),
        content: SectionContent::Table(dictionary_table(entries)),
    }
}

pub struct DesktopServicesRow {
    pub graphical_target: LatestSourceValue<GraphicalSessionTargetSource>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum DesktopServicesMessage {
    GraphicalTarget(
        Result<Arc<GraphicalSessionTarget>, <GraphicalSessionTargetSource as Source>::SourceError>,
    ),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DesktopServicesMessage {
    fn from(message: NodeStateMessage) -> Self {
        DesktopServicesMessage::State(message)
    }
}

impl PanelNode for DesktopServicesRow {
    type Message = DesktopServicesMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<SessionIdentitySource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DesktopServicesMessage> {
        fn value_view<'node>(
            config: &'node Config,
            session_identity: &'node LatestSourceValue<SessionIdentitySource>,
        ) -> Element<'node, DesktopServicesMessage> {
            NodeValue::from(session_identity).view(config, |_| Space::new().into())
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, DesktopServicesMessage> {
            IconGlyph::from(Phosphor::ListChecks(Weight::Regular))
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
        message: DesktopServicesMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DesktopServicesMessage> {
        match message {
            DesktopServicesMessage::GraphicalTarget(delivery) => {
                self.graphical_target.receive_pushed(delivery);
                NodeAction::None
            }
            DesktopServicesMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<DesktopServicesMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => self
                .session_bus
                .subscription(|session_bus| {
                    pushed_subscription(GraphicalSessionTargetSource { session_bus })
                })
                .map(DesktopServicesMessage::GraphicalTarget),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for DesktopServicesRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(DESKTOP_SERVICES_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let session_identity = from_parent;
        let sections: Vec<Section> = {
            once(session_identity.section(|_| desktop_services_section()))
                .chain(once(
                    self.graphical_target
                        .section(graphical_session_target_section),
                ))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
