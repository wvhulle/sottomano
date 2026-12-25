use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::Connectivity,
        nm_uplink_connectivity::{UplinkConnectivity, UplinkConnectivitySource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

const CONNECTIVITY_LIMITS: SeverityLimits<Connectivity> = SeverityLimits {
    warning: Connectivity::Portal,
    critical: Connectivity::Offline,
};

fn severity(connectivity: Connectivity) -> Severity {
    Crossing::AtOrAbove.severity(&connectivity, &CONNECTIVITY_LIMITS)
}

pub struct UplinkState {
    pub connectivity: LatestSourceValue<UplinkConnectivitySource>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum UplinkStateMessage {
    Connectivity(Result<UplinkConnectivity, <UplinkConnectivitySource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for UplinkStateMessage {
    fn from(message: NodeStateMessage) -> Self {
        UplinkStateMessage::State(message)
    }
}

impl UplinkState {
    pub(super) fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, UplinkStateMessage> {
        let connectivity = self.connectivity.get().map(|uplink| uplink.connectivity);
        let glyph = match connectivity {
            Some(Connectivity::Full) | None => Phosphor::CloudCheck(Weight::Regular),
            Some(Connectivity::Portal | Connectivity::Limited) => Phosphor::Cloud(Weight::Regular),
            Some(Connectivity::Offline) => Phosphor::CloudSlash(Weight::Regular),
        };
        let look = match connectivity {
            Some(connectivity) => StatusLook {
                severity: severity(connectivity),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);
        status_glyph(glyph.into(), look, config.theme.font.icon_size_px)
    }

    pub(super) fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, UplinkStateMessage> {
        NodeValue::from(&self.connectivity).view(config, |_| Space::new().into())
    }
}

impl PanelNode for UplinkState {
    type Message = UplinkStateMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, UplinkStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: UplinkStateMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<UplinkStateMessage> {
        match message {
            UplinkStateMessage::Connectivity(delivery) => {
                self.connectivity.receive(delivery, clock);
                let Some(uplink) = self.connectivity.get() else {
                    return NodeAction::None;
                };
                let alert = NodeAlert::crossing(
                    Crossing::AtOrAbove,
                    &uplink.connectivity,
                    &CONNECTIVITY_LIMITS,
                    |connectivity| format!("connectivity {connectivity}"),
                );
                self.state
                    .raised(&alert, &self.name(), config, clock, parent_state)
            }
            UplinkStateMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<UplinkStateMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(UplinkConnectivitySource { system_bus })
                })
                .map(UplinkStateMessage::Connectivity),
        }
    }
}

impl CardedNode for UplinkState {
    fn name(&self) -> NodeName {
        NodeName::fixed(UplinkConnectivitySource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.connectivity.section(|uplink| SectionBody {
                caption: Caption::Captioned(
                    "NetworkManager's own check whether the internet answers or a login portal is \
                     in the way."
                        .into(),
                ),
                content: SectionContent::Table(dictionary_table([LabeledValue::new(
                    "Internet",
                    uplink.connectivity.to_string(),
                )
                .level(severity(uplink.connectivity))])),
            })
        };
        self.gestures(config, from_parent).hover_card([sections])
    }
}

#[cfg(test)]
mod connectivity_severity_tests {
    use sottomano_system_readings::network_connectivity::network_manager_proxies::Connectivity;
    use sottomano_toml_config::severity::Severity;

    use super::severity;

    #[test]
    fn connectivity_keeps_its_severities() {
        assert_eq!(severity(Connectivity::Full), Severity::Normal);
        assert_eq!(severity(Connectivity::Portal), Severity::Warning);
        assert_eq!(severity(Connectivity::Limited), Severity::Warning);
        assert_eq!(severity(Connectivity::Offline), Severity::Critical);
    }
}
