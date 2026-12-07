use sottomano_surfaces::{
    background_runtime::background_work::snapshot_subscription,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
};

use crate::group_indicators::node_tree::CardedNode;
mod family_member;

use std::{
    collections::BTreeMap,
    fmt::Debug,
    future::{Future, ready},
    mem::take,
};

use corredo::popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::Section,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::{SnapshotFetch, SnapshotSource};
use sottomano_toml_config::Config;

pub use self::family_member::{FamilyMemberMessage, FamilyMemberRow, MemberLabel};
use super::{
    reconciled_rows::reconciled_rows,
    row_power::{PowerHints, RowPower},
};
use crate::group_indicators::{
    node_tree::{
        DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, NodeValue, PanelItem,
        PanelNode, PinState, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub trait ContainerFamily: Debug + Clone + Send + Sized + 'static {
    type Probe: SnapshotSource<StreamInputs = ()>;
    type Listings: SnapshotSource<StreamInputs = ()>;
    type Detail: SnapshotSource<StreamInputs = ()>;
    type Member: Clone;
    type PowerRequest: Debug + Clone + Send + 'static;

    const FAMILY: IndicatorGroupFamily;
    const GROUP_NAME: &'static str;
    const POWER_HINTS: PowerHints;

    fn group_glyph() -> IconGlyph;

    fn running_count(probe: &Self::Probe) -> usize;

    fn members(
        listings: &Self::Listings,
        detail: &SubscribedSnapshot<Self::Detail>,
    ) -> Vec<Self::Member>;

    fn member_name(member: &Self::Member) -> String;

    fn member_glyph(_member: &Self::Member) -> IconGlyph {
        Self::group_glyph()
    }

    fn member_look(_member: &Self::Member) -> StatusLook {
        StatusLook::default()
    }

    fn member_label(member: &Self::Member) -> MemberLabel;

    fn member_sections(member: &Self::Member, clock: Clock) -> Vec<Section>;

    fn member_power(member: &Self::Member) -> RowPower<Self::PowerRequest>;

    fn stop(
        request: Self::PowerRequest,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static;

    fn start(
        request: Self::PowerRequest,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static {
        ready(Err(GuestPowerError::StartUnsupported {
            group_name: Self::GROUP_NAME,
            request: format!("{request:?}"),
        }))
    }
}

pub struct ContainerFamilyGroup<Family: ContainerFamily> {
    pub probe: SubscribedSnapshot<Family::Probe>,
    pub listings: SubscribedSnapshot<Family::Listings>,
    pub detail: SubscribedSnapshot<Family::Detail>,
    pub members: BTreeMap<String, FamilyMemberRow<Family>>,
    pub restored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ContainerFamilyMessage<Family: ContainerFamily> {
    Probe(SnapshotFetch<Family::Probe>),
    Listings(SnapshotFetch<Family::Listings>),
    Detail(SnapshotFetch<Family::Detail>),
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
            probe: SubscribedSnapshot::default(),
            listings: SubscribedSnapshot::default(),
            detail: SubscribedSnapshot::default(),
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
                            (),
                            &self.state,
                        )
                        .map(move |message| ContainerFamilyMessage::Member(name.clone(), message)),
                    &self.state,
                )
            })
            .collect()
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
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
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
                                row.view(config, clock, DrawPlacement::PanelItem, (), &self.state)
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
                self.probe.receive(delivery, clock);
                NodeAction::None
            }
            ContainerFamilyMessage::Listings(delivery) => {
                self.listings.receive(delivery, clock);
                self.reconcile_members()
            }
            ContainerFamilyMessage::Detail(delivery) => {
                self.detail.receive(delivery, clock);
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
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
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
            snapshot_subscription::<Family::Probe>(()).map(ContainerFamilyMessage::Probe),
            if listed {
                snapshot_subscription::<Family::Listings>(()).map(ContainerFamilyMessage::Listings)
            } else {
                Subscription::none()
            },
            if detailed {
                snapshot_subscription::<Family::Detail>(()).map(ContainerFamilyMessage::Detail)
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
        match self.members.get(&row.to_string()) {
            Some(member) => Some(member.hover_card(config, clock, (), &self.state)),
            None => None,
        }
    }
}
