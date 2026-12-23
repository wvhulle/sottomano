use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;
mod family_member;

use std::{
    collections::BTreeMap,
    fmt::Debug,
    future::{Future, ready},
    mem::take,
};

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, NodeValue, PanelItem,
    PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{hover_card_body::Section, latest_source_value::LatestSourceValue},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::Source;
use sottomano_toml_config::Config;

pub use self::family_member::{FamilyMemberMessage, FamilyMemberRow, FamilyReadings, MemberLabel};
use super::{
    reconciled_rows::reconciled_rows,
    row_power::{PowerHints, RowPower},
};

pub trait ContainerFamily: Debug + Clone + Send + Sized + 'static {
    type Probe: Source;
    type Listings: Source;
    type Detail: Source;
    type Member: Clone;
    type PowerRequest: Debug + Clone + Send + 'static;

    const FAMILY: IndicatorGroupFamily;
    const POWER_HINTS: PowerHints;

    fn group_glyph() -> IconGlyph;

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>>;

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>>;

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>>;

    fn receive_probe(
        probe: &mut LatestSourceValue<Self::Probe>,
        outcome: Result<Arc<<Self::Probe as Source>::Value>, <Self::Probe as Source>::SourceError>,
        clock: Clock,
    );

    fn receive_listings(
        listings: &mut LatestSourceValue<Self::Listings>,
        outcome: Result<
            Arc<<Self::Listings as Source>::Value>,
            <Self::Listings as Source>::SourceError,
        >,
        clock: Clock,
    );

    fn receive_detail(
        detail: &mut LatestSourceValue<Self::Detail>,
        outcome: Result<
            Arc<<Self::Detail as Source>::Value>,
            <Self::Detail as Source>::SourceError,
        >,
        clock: Clock,
    );

    fn running_count(probe: &<Self::Probe as Source>::Value) -> usize;

    fn members(
        listings: &<Self::Listings as Source>::Value,
        detail: &LatestSourceValue<Self::Detail>,
    ) -> Vec<Self::Member>;

    fn member_name(member: &Self::Member) -> String;

    fn member_glyph(_member: &Self::Member) -> IconGlyph {
        Self::group_glyph()
    }

    fn member_look(_member: &Self::Member) -> StatusLook {
        StatusLook::default()
    }

    fn member_label(member: &Self::Member) -> MemberLabel;

    fn member_sections(
        member: &Self::Member,
        listings: &LatestSourceValue<Self::Listings>,
        detail: &LatestSourceValue<Self::Detail>,
        clock: Clock,
    ) -> Vec<Section>;

    fn member_power(member: &Self::Member) -> RowPower<Self::PowerRequest>;

    fn stop(
        request: Self::PowerRequest,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static;

    fn start(
        request: Self::PowerRequest,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static {
        ready(Err(GuestPowerError::StartUnsupported {
            group_name: Self::FAMILY.title(),
            request: format!("{request:?}"),
        }))
    }
}

pub struct ContainerFamilyGroup<Family: ContainerFamily> {
    pub probe: LatestSourceValue<Family::Probe>,
    pub listings: LatestSourceValue<Family::Listings>,
    pub detail: LatestSourceValue<Family::Detail>,
    pub members: BTreeMap<String, FamilyMemberRow<Family>>,
    pub restored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ContainerFamilyMessage<Family: ContainerFamily> {
    Probe(Result<Arc<<Family::Probe as Source>::Value>, <Family::Probe as Source>::SourceError>),
    Listings(
        Result<Arc<<Family::Listings as Source>::Value>, <Family::Listings as Source>::SourceError>,
    ),
    Detail(Result<Arc<<Family::Detail as Source>::Value>, <Family::Detail as Source>::SourceError>),
    Member(String, FamilyMemberMessage),
    State(NodeStateMessage),
}

impl<Family: ContainerFamily> From<NodeStateMessage> for ContainerFamilyMessage<Family> {
    fn from(message: NodeStateMessage) -> Self {
        ContainerFamilyMessage::State(message)
    }
}

impl<Family: ContainerFamily> Default for ContainerFamilyGroup<Family> {
    fn default() -> Self {
        Self {
            probe: LatestSourceValue::default(),
            listings: LatestSourceValue::default(),
            detail: LatestSourceValue::default(),
            members: BTreeMap::new(),
            restored: RestoredStates::default(),
            state: GroupState::from(IndicatorGroupIdentity::sole(Family::FAMILY)),
        }
    }
}

impl<Family: ContainerFamily> ContainerFamilyGroup<Family> {
    fn status_look(&self) -> StatusLook {
        match self.probe.get() {
            Some(probe) if Family::running_count(probe) > 0 => StatusLook::default(),
            Some(_) | None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    pub fn icon_view<'node>(
        &self,
        config: &Config,
    ) -> Element<'node, ContainerFamilyMessage<Family>> {
        status_glyph(
            Family::group_glyph(),
            self.status_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, ContainerFamilyMessage<Family>> {
        NodeValue::from(&self.listings).view(config, |_listings| Space::new().into())
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ContainerFamilyMessage<Family>>> {
        self.members
            .iter()
            .map(|(name, member)| {
                member.state.menu_item(
                    member
                        .view(
                            config,
                            clock,
                            DrawPlacement::MenuRow(layout),
                            self.family_readings(),
                            &self.state,
                        )
                        .map(move |message| ContainerFamilyMessage::Member(name.clone(), message)),
                    &self.state,
                )
            })
            .collect()
    }

    fn family_readings(&self) -> FamilyReadings<'_, Family> {
        FamilyReadings {
            listings: &self.listings,
            detail: &self.detail,
        }
    }

    fn reconcile_members(&mut self) -> NodeAction<ContainerFamilyMessage<Family>> {
        let Some(listings) = self.listings.get() else {
            return NodeAction::None;
        };
        self.members = reconciled_rows(
            take(&mut self.members),
            Family::members(listings, &self.detail),
            &self.state,
            &self.restored,
            Family::member_name,
            |kept: FamilyMemberRow<Family>, member| FamilyMemberRow { member, ..kept },
            |member, state| FamilyMemberRow { member, state },
        );
        NodeAction::None
    }

    fn forward_to_members(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ContainerFamilyMessage<Family>> {
        NodeAction::Batch(
            self.members
                .iter_mut()
                .map(|(name, member)| {
                    let name = name.clone();
                    member
                        .update(
                            FamilyMemberMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        )
                        .map(move |message| ContainerFamilyMessage::Member(name.clone(), message))
                })
                .collect(),
        )
    }

    fn members_liveness(&self) -> impl Iterator<Item = Liveness> + '_ {
        self.members
            .values()
            .map(|member| member.state.liveness(&self.state))
    }
}

impl<Family: ContainerFamily> PanelNode for ContainerFamilyGroup<Family> {
    type Message = ContainerFamilyMessage<Family>;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ContainerFamilyMessage<Family>> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(glyph_looks(
                        Family::group_glyph(),
                        self.status_look(),
                        config.theme.font.icon_size_px,
                    ))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_group: Vec<Element<'node, _>> = match self.state.pin {
                    PinState::Pinned => vec![
                        PanelItem::new(
                            row![self.icon_view(config), self.headline_view(config)]
                                .spacing(config.theme.spacing.item_gap)
                                .align_y(Alignment::Center)
                                .into(),
                        )
                        .group_view(&self.state, config),
                    ],
                    PinState::Unpinned => Vec::new(),
                };
                Row::with_children(
                    pinned_group.into_iter().chain(
                        self.members
                            .iter()
                            .filter(|(_name, row)| {
                                row.state.effective_pin(&self.state) == PinState::Pinned
                            })
                            .map(|(name, row)| {
                                row.view(
                                    config,
                                    clock,
                                    DrawPlacement::PanelItem,
                                    self.family_readings(),
                                    &self.state,
                                )
                                .map(move |message| {
                                    ContainerFamilyMessage::Member(name.clone(), message)
                                })
                            }),
                    ),
                )
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![self.icon_view(config), self.headline_view(config)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: ContainerFamilyMessage<Family>,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ContainerFamilyMessage<Family>> {
        match message {
            ContainerFamilyMessage::Probe(delivery) => {
                Family::receive_probe(&mut self.probe, delivery, clock);
                NodeAction::None
            }
            ContainerFamilyMessage::Listings(delivery) => {
                Family::receive_listings(&mut self.listings, delivery, clock);
                self.reconcile_members()
            }
            ContainerFamilyMessage::Detail(delivery) => {
                Family::receive_detail(&mut self.detail, delivery, clock);
                self.reconcile_members()
            }
            ContainerFamilyMessage::Member(name, message) => {
                let Some(member) = self.members.get_mut(&name) else {
                    return NodeAction::None;
                };
                member
                    .update(message, config, clock, &self.state)
                    .map(move |message| ContainerFamilyMessage::Member(name.clone(), message))
            }
            ContainerFamilyMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_members(&message, config, clock),
                ])
            }
            ContainerFamilyMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_members(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<ContainerFamilyMessage<Family>> {
        let listed = self.state.liveness() != Liveness::Closed
            || self
                .members_liveness()
                .any(|liveness| liveness != Liveness::Closed);
        let detailed = self.state.liveness() == Liveness::Open
            || self
                .members_liveness()
                .any(|liveness| liveness == Liveness::Open);
        Subscription::batch([
            Family::probe_subscription(),
            if listed {
                Family::listings_subscription()
            } else {
                Subscription::none()
            },
            if detailed {
                Family::detail_subscription()
            } else {
                Subscription::none()
            },
        ])
    }
}

impl<Family: ContainerFamily> ContainerFamilyGroup<Family> {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(Family::FAMILY.title())
    }

    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        self.members
            .get(&row.to_string())
            .map(|member| member.hover_card(config, clock, self.family_readings(), &self.state))
    }
}
