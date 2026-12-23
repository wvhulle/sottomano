use std::sync::Arc;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::SessionBus,
    voice_dictation_input::notulist_dbus_interface_mismatch::{
        NotulistInterfaceMismatch, NotulistInterfaceMismatchSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

const MISMATCH_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

const MISMATCH_REMEDY: &str =
    "build sottomano and notulist against the same notulist-dictation-proxy revision";

pub fn notulist_interface_mismatch_section(mismatch: &NotulistInterfaceMismatch) -> SectionBody {
    SectionBody::from(dictionary_table(interface_mismatch_rows(mismatch)))
}

fn interface_mismatch_rows(mismatch: &NotulistInterfaceMismatch) -> [LabeledValue; 3] {
    let offered_description = if mismatch.offered_versions.is_empty() {
        "no version of this interface".to_owned()
    } else {
        mismatch.offered_versions.join(", ")
    };
    [
        LabeledValue::new("Expected", mismatch.expected_interface.clone()),
        LabeledValue::new("Offered", offered_description),
        LabeledValue::new("Fix", MISMATCH_REMEDY),
    ]
}

pub struct InterfaceMismatch {
    pub mismatch: LatestSourceValue<NotulistInterfaceMismatchSource>,
    pub state: IndicatorState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum InterfaceMismatchMessage {
    Mismatch(
        Result<
            Arc<NotulistInterfaceMismatch>,
            <NotulistInterfaceMismatchSource as Source>::SourceError,
        >,
    ),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for InterfaceMismatchMessage {
    fn from(message: NodeStateMessage) -> Self {
        InterfaceMismatchMessage::State(message)
    }
}

impl InterfaceMismatch {
    pub fn presence(&self) -> Presence {
        match NodeValue::from(&self.mismatch) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, InterfaceMismatchMessage> {
        NodeValue::from(&self.mismatch).view(config, |_| Space::new().into())
    }
}

impl PanelNode for InterfaceMismatch {
    type Message = InterfaceMismatchMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, InterfaceMismatchMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, InterfaceMismatchMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::LinkBreak(Weight::Regular)),
                MISMATCH_LOOK,
                config.theme.font.icon_size_px,
            )
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: InterfaceMismatchMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<InterfaceMismatchMessage> {
        match message {
            InterfaceMismatchMessage::Mismatch(delivery) => {
                self.mismatch.receive_pushed(delivery);
                match self.mismatch.get() {
                    Some(_) => self.state.raised(
                        &NodeAlert::from(MISMATCH_LOOK),
                        &self.name(),
                        config,
                        clock,
                        parent_state,
                    ),
                    None => NodeAction::None,
                }
            }
            InterfaceMismatchMessage::State(message) => {
                self.session_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<InterfaceMismatchMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .session_bus
                .subscription(|session_bus| {
                    pushed_subscription(NotulistInterfaceMismatchSource { session_bus })
                })
                .map(InterfaceMismatchMessage::Mismatch),
        }
    }
}

impl CardedNode for InterfaceMismatch {
    fn name(&self) -> NodeName {
        NodeName::fixed(NotulistInterfaceMismatchSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.mismatch.section(notulist_interface_mismatch_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
