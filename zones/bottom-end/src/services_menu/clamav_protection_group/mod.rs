use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::badged,
    node_tree::{
        CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
        KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures, NodeStateMessage,
        Presence, panel_node::PanelNode, toasting_indicator,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::protection_indicators::ProtectionIndicatorKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use self::{
    protection_feeds::{ProtectionDelivery, ProtectionReadings},
    protection_state::ProtectionStateIndicator,
    scan_progress::ScanProgressIndicator,
    signature_freshness::SignatureFreshnessIndicator,
    unresolved_detections::UnresolvedDetectionCount,
};
use crate::services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage};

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
    pub indicators: BTreeMap<ProtectionIndicatorKey, Box<dyn IndicatorNode<ClamavProtectionGroup>>>,
    pub state: GroupState,
}

impl Default for ClamavProtectionGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::ClamavProtection,
        ));
        Self {
            readings: ProtectionReadings::default(),
            indicators: {
                let indicators: [(
                    ProtectionIndicatorKey,
                    Box<dyn IndicatorNode<ClamavProtectionGroup>>,
                ); 4] = [
                    (
                        ProtectionIndicatorKey::UnresolvedDetections,
                        toasting_indicator(
                            AlertWatch::Watched,
                            UnresolvedDetectionCount::default(),
                        ),
                    ),
                    (
                        ProtectionIndicatorKey::ProtectionState,
                        Box::new(ProtectionStateIndicator::default()),
                    ),
                    (
                        ProtectionIndicatorKey::SignatureFreshness,
                        Box::new(SignatureFreshnessIndicator::default()),
                    ),
                    (
                        ProtectionIndicatorKey::ScanProgress,
                        Box::new(ScanProgressIndicator::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ClamavProtectionGroup {
    type ChildKey = ProtectionIndicatorKey;
    type Child = dyn IndicatorNode<ClamavProtectionGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ProtectionInput<'parent>;
    type Message = ClamavProtectionMessage;

    fn child_keys(&self) -> impl Iterator<Item = ProtectionIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ClamavProtectionGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::ClamavProtection.title())
    }
}

impl GroupNode for ClamavProtectionGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, _input: ()) -> Presence {
        self.readings.presence()
    }

    fn child_input(&self, (): ()) -> ProtectionInput<'_> {
        ProtectionInput {
            readings: &self.readings,
            group_state: &self.state,
        }
    }

    fn headline<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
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
            value: self[ProtectionIndicatorKey::UnresolvedDetections].headline_value(
                ProtectionIndicatorKey::UnresolvedDetections,
                self.child_input(input),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[ProtectionIndicatorKey::UnresolvedDetections].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        message: ClamavProtectionMessage,
        _input: (),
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
                Self::readings_changed(
                    &mut self.indicators,
                    |changed_key| *changed_key == changed_indicator,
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
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    &self.state,
                    config,
                    clock,
                )
            }
            ClamavProtectionMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<ClamavProtectionMessage> {
        let group_liveness = self.state.liveness();
        Subscription::batch(
            self.child_keys()
                .filter(|key| match key {
                    ProtectionIndicatorKey::UnresolvedDetections => true,
                    ProtectionIndicatorKey::ProtectionState
                    | ProtectionIndicatorKey::SignatureFreshness
                    | ProtectionIndicatorKey::ScanProgress => {
                        [group_liveness, self.liveness_among([*key], &self.state)]
                            .iter()
                            .any(|liveness| *liveness != Liveness::Closed)
                    }
                })
                .map(|key| self.readings.feed_subscription(key)),
        )
        .map(ClamavProtectionMessage::Delivered)
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, ClamavProtectionMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, ClamavProtectionMessage>) -> Self {
        ServicesMenuMessage::ClamavProtection(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for ClamavProtectionMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::ClamavProtection(message) => Ok(message),
            other => Err(other),
        }
    }
}
