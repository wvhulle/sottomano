pub mod protection_reading_row;
mod protection_state;
mod scan_progress;
mod signature_freshness;
pub mod unresolved_detections;

use std::sync::Arc;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use protection_status_proxy::{LatestDetection, ProtectionState, ScanProgress, SignatureFreshness};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::badged,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    clamav_protection::lazaret_dbus_unresolved_detections::UnresolvedDetections,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus},
};
use sottomano_toml_config::Config;

use self::{
    protection_reading_row::ProtectionReadingRow,
    unresolved_detections::{DetectionReadings, UnresolvedDetectionCount},
};
use crate::services_menu::{row_shown, snapshot_presence};

pub struct ClamavProtectionGroup {
    pub unresolved: LatestSourceValue<UnresolvedDetections>,
    pub latest_detection: LatestSourceValue<LatestDetection>,
    pub protection: LatestSourceValue<ProtectionState>,
    pub freshness: LatestSourceValue<SignatureFreshness>,
    pub scan: LatestSourceValue<ScanProgress>,
    pub unresolved_detections: UnresolvedDetectionCount,
    pub protection_state: ProtectionReadingRow<ProtectionState>,
    pub signature_freshness: ProtectionReadingRow<SignatureFreshness>,
    pub scan_progress: ProtectionReadingRow<ScanProgress>,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum ClamavProtectionMessage {
    Unresolved(Result<Arc<UnresolvedDetections>, BusReadError>),
    LatestDetection(Result<Arc<LatestDetection>, BusReadError>),
    Protection(Result<Arc<ProtectionState>, BusReadError>),
    Freshness(Result<Arc<SignatureFreshness>, BusReadError>),
    Scan(Result<Arc<ScanProgress>, BusReadError>),
    UnresolvedDetections(NodeStateMessage),
    ProtectionState(NodeStateMessage),
    SignatureFreshness(NodeStateMessage),
    ScanProgress(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ClamavProtectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClamavProtectionMessage::State(message)
    }
}

impl Default for ClamavProtectionGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::ClamavProtection,
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            session_bus: BusLink::Connecting,
            unresolved: LatestSourceValue::default(),
            latest_detection: LatestSourceValue::default(),
            protection: LatestSourceValue::default(),
            freshness: LatestSourceValue::default(),
            scan: LatestSourceValue::default(),
            unresolved_detections: UnresolvedDetectionCount {
                state: row_state(UnresolvedDetections::NAME),
            },
            protection_state: ProtectionReadingRow::from(row_state(ProtectionState::NAME)),
            signature_freshness: ProtectionReadingRow::from(row_state(SignatureFreshness::NAME)),
            scan_progress: ProtectionReadingRow::from(row_state(ScanProgress::NAME)),
            state,
        }
    }
}

impl ClamavProtectionGroup {
    fn detection_readings(&self) -> DetectionReadings<'_> {
        DetectionReadings {
            unresolved: &self.unresolved,
            latest_detection: &self.latest_detection,
        }
    }

    #[must_use]
    pub fn presence(&self) -> Presence {
        snapshot_presence(&self.unresolved, |_detections| Presence::Listed)
    }

    fn icon_view<'node>(config: &Config) -> Element<'node, ClamavProtectionMessage> {
        IconGlyph::from(Phosphor::Shield(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, ClamavProtectionMessage> {
        self.unresolved_detections
            .view(config, clock, place, self.detection_readings(), &self.state)
            .map(ClamavProtectionMessage::UnresolvedDetections)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClamavProtectionMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, ClamavProtectionMessage>) -> Placed,
    ) -> Vec<Placed> {
        let presence = self.presence();
        let shown = |row_state: &IndicatorState| {
            row_shown(place, presence, row_state.effective_pin(&self.state))
        };
        [
            shown(&self.unresolved_detections.state).then(|| {
                placed(
                    &self.unresolved_detections.state,
                    self.headline_view(config, clock, place),
                )
            }),
            shown(&self.protection_state.state).then(|| {
                placed(
                    &self.protection_state.state,
                    self.protection_state
                        .view(config, clock, place, &self.protection, &self.state)
                        .map(ClamavProtectionMessage::ProtectionState),
                )
            }),
            shown(&self.signature_freshness.state).then(|| {
                placed(
                    &self.signature_freshness.state,
                    self.signature_freshness
                        .view(config, clock, place, &self.freshness, &self.state)
                        .map(ClamavProtectionMessage::SignatureFreshness),
                )
            }),
            shown(&self.scan_progress.state).then(|| {
                placed(
                    &self.scan_progress.state,
                    self.scan_progress
                        .view(config, clock, place, &self.scan, &self.state)
                        .map(ClamavProtectionMessage::ScanProgress),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClamavProtectionMessage> {
        NodeAction::Batch(vec![
            self.unresolved_detections
                .update(message.clone(), config, clock, &self.state)
                .map(ClamavProtectionMessage::UnresolvedDetections),
            self.protection_state
                .update(message.clone(), config, clock, &self.state)
                .map(ClamavProtectionMessage::ProtectionState),
            self.signature_freshness
                .update(message.clone(), config, clock, &self.state)
                .map(ClamavProtectionMessage::SignatureFreshness),
            self.scan_progress
                .update(message.clone(), config, clock, &self.state)
                .map(ClamavProtectionMessage::ScanProgress),
        ])
    }

    fn readers_live(&self, row_state: &IndicatorState) -> bool {
        [self.state.liveness(), row_state.liveness(&self.state)]
            .iter()
            .any(|liveness| *liveness != Liveness::Closed)
    }
}

impl PanelNode for ClamavProtectionGroup {
    type Message = ClamavProtectionMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ClamavProtectionMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| ClamavProtectionGroup::icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned && self.presence() == Presence::Listed)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => badged(
                config,
                row![
                    ClamavProtectionGroup::icon_view(config),
                    self.headline_view(config, clock, placement)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
                UnresolvedDetectionCount::badge(&self.unresolved),
                StatusLook::default(),
            ),
        }
    }

    fn update(
        &mut self,
        message: ClamavProtectionMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ClamavProtectionMessage> {
        match message {
            ClamavProtectionMessage::Unresolved(delivery) => {
                self.unresolved.receive_pushed(delivery);
                NodeAction::None
            }
            ClamavProtectionMessage::LatestDetection(delivery) => {
                self.latest_detection.receive_pushed(delivery);
                NodeAction::None
            }
            ClamavProtectionMessage::Protection(delivery) => {
                self.protection.receive_pushed(delivery);
                NodeAction::None
            }
            ClamavProtectionMessage::Freshness(delivery) => {
                self.freshness.receive_pushed(delivery);
                NodeAction::None
            }
            ClamavProtectionMessage::Scan(delivery) => {
                self.scan.receive_pushed(delivery);
                NodeAction::None
            }
            ClamavProtectionMessage::UnresolvedDetections(message) => self
                .unresolved_detections
                .update(message, config, clock, &self.state)
                .map(ClamavProtectionMessage::UnresolvedDetections),
            ClamavProtectionMessage::ProtectionState(message) => self
                .protection_state
                .update(message, config, clock, &self.state)
                .map(ClamavProtectionMessage::ProtectionState),
            ClamavProtectionMessage::SignatureFreshness(message) => self
                .signature_freshness
                .update(message, config, clock, &self.state)
                .map(ClamavProtectionMessage::SignatureFreshness),
            ClamavProtectionMessage::ScanProgress(message) => self
                .scan_progress
                .update(message, config, clock, &self.state)
                .map(ClamavProtectionMessage::ScanProgress),
            ClamavProtectionMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ClamavProtectionMessage::State(message) => {
                self.session_bus.adopt(&message);
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ClamavProtectionMessage> {
        let latest_detection_feed = if self.readers_live(&self.unresolved_detections.state) {
            self.session_bus
                .subscription(pushed_subscription::<LatestDetection>)
                .map(ClamavProtectionMessage::LatestDetection)
        } else {
            Subscription::none()
        };
        let protection_feed = if self.readers_live(&self.protection_state.state) {
            self.session_bus
                .subscription(pushed_subscription::<ProtectionState>)
                .map(ClamavProtectionMessage::Protection)
        } else {
            Subscription::none()
        };
        let freshness_feed = if self.readers_live(&self.signature_freshness.state) {
            self.session_bus
                .subscription(pushed_subscription::<SignatureFreshness>)
                .map(ClamavProtectionMessage::Freshness)
        } else {
            Subscription::none()
        };
        let scan_feed = if self.readers_live(&self.scan_progress.state) {
            self.session_bus
                .subscription(pushed_subscription::<ScanProgress>)
                .map(ClamavProtectionMessage::Scan)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            self.session_bus
                .subscription(pushed_subscription::<UnresolvedDetections>)
                .map(ClamavProtectionMessage::Unresolved),
            latest_detection_feed,
            protection_feed,
            freshness_feed,
            scan_feed,
        ])
    }
}

impl ClamavProtectionGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ClamavProtection.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.unresolved_detections.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.unresolved_detections.name() => {
                Some(self.unresolved_detections.hover_card(
                    config,
                    clock,
                    self.detection_readings(),
                    &self.state,
                ))
            }
            name if *name == self.protection_state.name() => Some(
                self.protection_state
                    .hover_card(config, clock, &self.protection, &self.state),
            ),
            name if *name == self.signature_freshness.name() => Some(
                self.signature_freshness
                    .hover_card(config, clock, &self.freshness, &self.state),
            ),
            name if *name == self.scan_progress.name() => {
                Some(
                    self.scan_progress
                        .hover_card(config, clock, &self.scan, &self.state),
                )
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sottomano_panel_nodes::group_indicators::node_tree::Presence;
    use sottomano_system_readings::{
        clamav_protection::lazaret_dbus_unresolved_detections::UnresolvedDetections,
        system_protocol_clients::dbus_desktop_buses::BusReadError,
    };

    use super::ClamavProtectionGroup;

    #[test]
    fn the_group_is_unlisted_while_lazaret_is_absent() {
        let mut protection_group = ClamavProtectionGroup::default();
        protection_group
            .unresolved
            .receive_pushed(Err(BusReadError::Absent));
        assert_eq!(protection_group.presence(), Presence::Unlisted);
        protection_group
            .unresolved
            .receive_pushed(Ok(Arc::new(UnresolvedDetections { detection_count: 1 })));
        assert_eq!(protection_group.presence(), Presence::Listed);
    }
}
