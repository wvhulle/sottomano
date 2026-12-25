mod protection_cards;
pub mod protection_feeds;
#[cfg(test)]
mod protection_group_tests;
mod protection_state;
mod scan_progress;
mod signature_freshness;
pub mod unresolved_detections;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::ToastBell,
    indicator_drawing::badged,
    node_tree::{
        BusLink, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode, PinState, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    clamav_protection::{
        lazaret_dbus_daemon_state::DaemonStateSource, lazaret_dbus_manual_scan::ManualScanSource,
        lazaret_dbus_on_access_state::OnAccessStateSource,
        lazaret_dbus_open_detections::OpenDetectionsSource,
        lazaret_dbus_protection_reductions::ReductionsReadingSource,
        lazaret_dbus_scheduled_scan::ScheduledScanSource,
        lazaret_dbus_signature_database::DatabaseReadingSource,
        lazaret_dbus_updater_state::UpdaterStateSource,
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::Config;

use self::{
    protection_feeds::ProtectionDelivery,
    protection_state::{PROTECTION_STATE_NAME, ProtectionReadings, ProtectionStateIndicator},
    scan_progress::{SCAN_PROGRESS_NAME, ScanProgressIndicator, ScanReadings},
    signature_freshness::{
        FreshnessReadings, SIGNATURE_FRESHNESS_NAME, SignatureFreshnessIndicator,
    },
    unresolved_detections::UnresolvedDetectionCount,
};
use crate::services_menu::row_shown;

pub struct ClamavProtectionGroup {
    pub detections: LatestSourceValue<OpenDetectionsSource>,
    pub daemon: LatestSourceValue<DaemonStateSource>,
    pub on_access: LatestSourceValue<OnAccessStateSource>,
    pub reductions: LatestSourceValue<ReductionsReadingSource>,
    pub database: LatestSourceValue<DatabaseReadingSource>,
    pub updater: LatestSourceValue<UpdaterStateSource>,
    pub manual_scan: LatestSourceValue<ManualScanSource>,
    pub scheduled_scan: LatestSourceValue<ScheduledScanSource>,
    pub unresolved_detections: UnresolvedDetectionCount,
    pub protection_state: ProtectionStateIndicator,
    pub signature_freshness: SignatureFreshnessIndicator,
    pub scan_progress: ScanProgressIndicator,
    pub state: GroupState,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum ClamavProtectionMessage {
    Delivered(ProtectionDelivery),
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
            detections: LatestSourceValue::default(),
            daemon: LatestSourceValue::default(),
            on_access: LatestSourceValue::default(),
            reductions: LatestSourceValue::default(),
            database: LatestSourceValue::default(),
            updater: LatestSourceValue::default(),
            manual_scan: LatestSourceValue::default(),
            scheduled_scan: LatestSourceValue::default(),
            unresolved_detections: UnresolvedDetectionCount {
                state: IndicatorState {
                    bell: ToastBell::Present {
                        default_watch: AlertWatch::Watched,
                    },
                    ..row_state(OpenDetectionsSource::NAME)
                },
            },
            protection_state: ProtectionStateIndicator {
                state: row_state(PROTECTION_STATE_NAME),
            },
            signature_freshness: SignatureFreshnessIndicator {
                state: row_state(SIGNATURE_FRESHNESS_NAME),
            },
            scan_progress: ScanProgressIndicator {
                state: row_state(SCAN_PROGRESS_NAME),
            },
            state,
        }
    }
}

impl ClamavProtectionGroup {
    fn protection_readings(&self) -> ProtectionReadings<'_> {
        ProtectionReadings {
            daemon: &self.daemon,
            on_access: &self.on_access,
            reductions: &self.reductions,
        }
    }

    fn freshness_readings(&self) -> FreshnessReadings<'_> {
        FreshnessReadings {
            database: &self.database,
            updater: &self.updater,
        }
    }

    fn scan_readings(&self) -> ScanReadings<'_> {
        ScanReadings {
            manual_scan: &self.manual_scan,
            scheduled_scan: &self.scheduled_scan,
        }
    }

    #[must_use]
    pub fn presence(&self) -> Presence {
        NodeValue::from(&self.detections).presence(|_detections| Presence::Listed)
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
            .view(config, clock, place, &self.detections, &self.state)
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
                        .view(
                            config,
                            clock,
                            place,
                            self.protection_readings(),
                            &self.state,
                        )
                        .map(ClamavProtectionMessage::ProtectionState),
                )
            }),
            shown(&self.signature_freshness.state).then(|| {
                placed(
                    &self.signature_freshness.state,
                    self.signature_freshness
                        .view(config, clock, place, self.freshness_readings(), &self.state)
                        .map(ClamavProtectionMessage::SignatureFreshness),
                )
            }),
            shown(&self.scan_progress.state).then(|| {
                placed(
                    &self.scan_progress.state,
                    self.scan_progress
                        .view(config, clock, place, self.scan_readings(), &self.state)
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
                    .toggles(
                        self.state
                            .toggles(config, [self.unresolved_detections.state.bell]),
                    ),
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
                UnresolvedDetectionCount::badge(&self.detections),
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
            ClamavProtectionMessage::Delivered(delivery) => {
                self.receive_delivery(delivery, config, clock)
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
        self.protection_feeds()
            .map(ClamavProtectionMessage::Delivered)
    }
}
