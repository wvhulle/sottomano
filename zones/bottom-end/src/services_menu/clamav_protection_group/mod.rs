use std::{
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Row};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::badged,
    node_tree::{
        CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
        KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, Presence,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source, clamav_protection::lazaret_dbus_open_detections::OpenDetectionsSource,
};
use sottomano_toml_config::Config;

use self::{
    protection_feeds::{ProtectionDelivery, ProtectionReadings},
    protection_state::ProtectionStateIndicator,
    scan_progress::ScanProgressIndicator,
    signature_freshness::SignatureFreshnessIndicator,
    unresolved_detections::UnresolvedDetectionCount,
};

pub mod protection_feeds;
#[cfg(test)]
mod protection_group_tests;
mod protection_state;
mod scan_progress;
mod signature_freshness;
pub mod unresolved_detections;

#[derive(Debug, Clone)]
pub enum ClamavProtectionMessage {
    Delivered(ProtectionDelivery),
    Indicator(KeyedChildEvent<ProtectionIndicatorKey, Infallible>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct ProtectionInput<'parent> {
    pub readings: &'parent ProtectionReadings,
    pub group_state: &'parent GroupState,
}

pub struct ClamavProtectionGroup {
    pub readings: ProtectionReadings,
    pub indicators: ChildNodes<ClamavProtectionGroup>,
    pub state: GroupState,
}

impl Default for ClamavProtectionGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::ClamavProtection,
        ));
        Self {
            readings: ProtectionReadings::default(),
            indicators: ChildNodes::default()
                .toasting(
                    &state,
                    ProtectionIndicatorKey::UnresolvedDetections,
                    AlertWatch::Watched,
                    UnresolvedDetectionCount::default(),
                )
                .quiet(
                    &state,
                    ProtectionIndicatorKey::ProtectionState,
                    ProtectionStateIndicator::default(),
                )
                .quiet(
                    &state,
                    ProtectionIndicatorKey::SignatureFreshness,
                    SignatureFreshnessIndicator::default(),
                )
                .quiet(
                    &state,
                    ProtectionIndicatorKey::ScanProgress,
                    ScanProgressIndicator::default(),
                ),
            state,
        }
    }
}

impl From<KeyedChildEvent<ProtectionIndicatorKey, Infallible>> for ClamavProtectionMessage {
    fn from(event: KeyedChildEvent<ProtectionIndicatorKey, Infallible>) -> Self {
        ClamavProtectionMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ClamavProtectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClamavProtectionMessage::State(message)
    }
}

impl Index<ProtectionIndicatorKey> for ClamavProtectionGroup {
    type Output = dyn IndicatorNode<ClamavProtectionGroup>;

    fn index(&self, key: ProtectionIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for ClamavProtectionGroup {
    type ChildKey = ProtectionIndicatorKey;
    type Child = dyn IndicatorNode<ClamavProtectionGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ProtectionInput<'parent>;
    type Message = ClamavProtectionMessage;

    fn child_keys(&self) -> impl Iterator<Item = ProtectionIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ClamavProtectionGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ClamavProtection.title())
    }
}

impl ClamavProtectionGroup {
    const fn input(&self) -> ProtectionInput<'_> {
        ProtectionInput {
            readings: &self.readings,
            group_state: &self.state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClamavProtectionMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ClamavProtectionMessage> {
        if self.readings.presence() == Presence::Unlisted
            && matches!(placement, DrawPlacement::PanelItem)
        {
            return Row::new().into();
        }
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: match placement {
                    DrawPlacement::PanelItem | DrawPlacement::Handle(_) => badged(
                        config,
                        IconGlyph::from(Phosphor::Shield(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color),
                        UnresolvedDetectionCount::badge(&self.readings.detections),
                        StatusLook::default(),
                    ),
                    DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => {
                        IconGlyph::from(Phosphor::Shield(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color)
                    }
                },
                value: self.indicators.value(
                    ProtectionIndicatorKey::UnresolvedDetections,
                    self.input(),
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            self.input(),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::fixed(OpenDetectionsSource::NAME);
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: ClamavProtectionMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClamavProtectionMessage> {
        match message {
            ClamavProtectionMessage::Delivered(delivery) => {
                let changed_indicator = self.readings.receive(delivery, clock);
                let input = ProtectionInput {
                    readings: &self.readings,
                    group_state: &self.state,
                };
                self.indicators.reading_changed(
                    changed_indicator,
                    input,
                    &self.state,
                    config,
                    clock,
                )
            }
            ClamavProtectionMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = ProtectionInput {
                    readings: &self.readings,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            ClamavProtectionMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<ClamavProtectionMessage> {
        let group_liveness = self.state.liveness();
        Subscription::batch(
            self.child_keys()
                .filter(|key| match key {
                    ProtectionIndicatorKey::UnresolvedDetections => true,
                    ProtectionIndicatorKey::ProtectionState
                    | ProtectionIndicatorKey::SignatureFreshness
                    | ProtectionIndicatorKey::ScanProgress => {
                        [group_liveness, self.indicators.liveness(*key, &self.state)]
                            .iter()
                            .any(|liveness| *liveness != Liveness::Closed)
                    }
                })
                .map(|key| self.readings.feed_subscription(key)),
        )
        .map(ClamavProtectionMessage::Delivered)
    }
}
