mod container_family_row;
use std::{
    fmt::Debug,
    future::{Future, ready},
};

use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::{SnapshotDelivery, SnapshotSource};
use sottomano_toml_config::Config;

use self::container_family_row::ContainerFamilyRow;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::SwitchPosition,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};

pub enum RowPower<PowerRequest> {
    SwitchedOn(PowerRequest),
    SwitchedOff(PowerRequest),
    Stoppable(PowerRequest),
}

pub struct FamilyIndicator<'view, Family: ContainerFamily> {
    pub indicator: GroupIndicator<'view>,
    pub power: RowPower<Family::PowerRequest>,
}

pub trait ContainerFamily: Debug + Clone + Sized + 'static {
    type Probe: SnapshotSource<StreamInputs = ()>;
    type Listings: SnapshotSource<StreamInputs = ()>;
    type Detail: SnapshotSource<StreamInputs = ()>;
    type PowerRequest: Debug + Clone + Send + 'static;

    const FAMILY: IndicatorGroupFamily;
    const GROUP_NAME: &'static str;
    const STOP_HINT: &'static str;
    const START_HINT: &'static str = "start";

    fn group_glyph() -> IconGlyph;

    fn running_count(probe: &Self::Probe) -> usize;

    fn listing_indicators(listings: &Self::Listings) -> Vec<FamilyIndicator<'_, Self>>;

    fn detail_indicators(detail: &Self::Detail) -> Vec<FamilyIndicator<'_, Self>>;

    fn stopped_indicators(_listings: &Self::Listings) -> Vec<FamilyIndicator<'_, Self>> {
        Vec::new()
    }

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
    probe: SubscribedSnapshot<Family::Probe>,
    listings: SubscribedSnapshot<Family::Listings>,
    detail: SubscribedSnapshot<Family::Detail>,
}

impl<Family: ContainerFamily> Default for ContainerFamilyGroup<Family> {
    fn default() -> Self {
        Self {
            probe: SubscribedSnapshot::default(),
            listings: SubscribedSnapshot::default(),
            detail: SubscribedSnapshot::default(),
        }
    }
}

#[derive(Debug)]
pub enum ContainerFamilyMessage<Family: ContainerFamily> {
    Probe(SnapshotDelivery<Family::Probe>),
    Listings(SnapshotDelivery<Family::Listings>),
    Detail(SnapshotDelivery<Family::Detail>),
    PowerChangeRefused(GuestPowerError),
}

#[derive(Debug, Clone)]
pub enum ContainerFamilyInteraction<Family: ContainerFamily> {
    Stop(Family::PowerRequest),
    Start(Family::PowerRequest),
}

impl<Family: ContainerFamily> ContainerFamilyGroup<Family>
where
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
{
    pub fn subscription(&self) -> Subscription<ContainerFamilyMessage<Family>> {
        snapshot_subscription::<Family::Probe>(()).map(ContainerFamilyMessage::Probe)
    }

    pub fn update(
        &mut self,
        message: ContainerFamilyMessage<Family>,
        clock: Clock,
    ) -> Task<ContainerFamilyMessage<Family>> {
        match message {
            ContainerFamilyMessage::Probe(delivery) => self.probe.receive(delivery, clock),
            ContainerFamilyMessage::Listings(delivery) => self.listings.receive(delivery, clock),
            ContainerFamilyMessage::Detail(delivery) => self.detail.receive(delivery, clock),
            ContainerFamilyMessage::PowerChangeRefused(refusal) => {
                tracing::warn!(group = Family::GROUP_NAME, %refusal, "power change refused");
            }
        }
        Task::none()
    }

    pub fn interact(
        &mut self,
        interaction: ContainerFamilyInteraction<Family>,
    ) -> Task<ContainerFamilyMessage<Family>> {
        match interaction {
            ContainerFamilyInteraction::<Family>::Stop(request) => {
                refused_power_change(Family::stop(request))
            }
            ContainerFamilyInteraction::<Family>::Start(request) => {
                refused_power_change(Family::start(request))
            }
        }
    }

    fn detail_indicators(&self) -> Vec<FamilyIndicator<'_, Family>> {
        self.detail
            .get()
            .map(|detail| Family::detail_indicators(detail))
            .unwrap_or_default()
    }

    fn indicator_rows(&self) -> Vec<GroupIndicator<'_>> {
        let listed_indicator = |row| switchable_indicator(stamped_by_source(&self.listings, row));
        let detail_indicators = self.detail_indicators();
        if detail_indicators.is_empty() {
            return self.listings.indicator_rows(
                |listings| {
                    Family::listing_indicators(listings)
                        .into_iter()
                        .chain(Family::stopped_indicators(listings))
                        .map(listed_indicator)
                        .collect()
                },
                Family::group_glyph(),
            );
        }
        let stopped_indicators = self
            .listings
            .get()
            .map(|listings| Family::stopped_indicators(listings))
            .unwrap_or_default();
        detail_indicators
            .into_iter()
            .map(|row| switchable_indicator(stamped_by_source(&self.detail, row)))
            .chain(stopped_indicators.into_iter().map(listed_indicator))
            .collect()
    }
}

fn refused_power_change<Family: ContainerFamily>(
    power_change: impl Future<Output = Result<(), GuestPowerError>> + Send + 'static,
) -> Task<ContainerFamilyMessage<Family>> {
    Task::future(async move { power_change.await.err() })
        .and_then(|refusal| Task::done(ContainerFamilyMessage::PowerChangeRefused(refusal)))
}

fn stamped_by_source<'view, Family: ContainerFamily, Source: SnapshotSource>(
    source: &'view SubscribedSnapshot<Source>,
    row: FamilyIndicator<'view, Family>,
) -> FamilyIndicator<'view, Family> {
    FamilyIndicator {
        indicator: row
            .indicator
            .wrap_hover_card(move |sections| source.hover_card_with(sections)),
        ..row
    }
}

fn switchable_indicator<Family: ContainerFamily>(
    row: FamilyIndicator<'_, Family>,
) -> GroupIndicator<'_>
where
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
{
    let indicator = row.indicator;
    match row.power {
        RowPower::SwitchedOn(request) => indicator.on_switch_press(
            SwitchPosition::On,
            Family::STOP_HINT,
            ContainerFamilyInteraction::<Family>::Stop(request),
        ),
        RowPower::SwitchedOff(request) => indicator.on_switch_press(
            SwitchPosition::Off,
            Family::START_HINT,
            ContainerFamilyInteraction::<Family>::Start(request),
        ),
        RowPower::Stoppable(request) => indicator.on_stop_press(
            Family::STOP_HINT,
            ContainerFamilyInteraction::<Family>::Stop(request),
        ),
    }
}

pub struct ContainerFamilyGroupNode<'model, Family: ContainerFamily> {
    pub family_group: &'model ContainerFamilyGroup<Family>,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model, Family: ContainerFamily> ContainerFamilyGroupNode<'model, Family>
where
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
{
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(Family::FAMILY)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(Family::FAMILY.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            Family::FAMILY,
            GroupIndicator::glyph_only(Family::FAMILY.title(), Family::group_glyph())
                .with_status_look(match self.family_group.probe.get() {
                    Some(probe) if Family::running_count(probe) > 0 => StatusLook::default(),
                    Some(_) | None => StatusLook {
                        activity: Activity::Off,
                        ..StatusLook::default()
                    },
                }),
        )
    }
}

impl<'model, Family: ContainerFamily> PanelNode<'model> for ContainerFamilyGroupNode<'model, Family>
where
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
{
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        snapshot_subscription::<Family::Listings>(())
            .map(ContainerFamilyMessage::Listings)
            .map(Into::into)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .family_group
            .indicator_rows()
            .into_iter()
            .map(|indicator| Box::new(ContainerFamilyRow { group, indicator }) as BoxedNode<'model>)
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: "container details",
                },
                liveness: Liveness::Pinned,
                subscribe: || {
                    snapshot_subscription::<Family::Detail>(())
                        .map(ContainerFamilyMessage::Detail)
                        .map(Into::into)
                },
            }) as BoxedNode<'model>])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl<Family: ContainerFamily> Clone for ContainerFamilyGroupNode<'_, Family> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Family: ContainerFamily> Copy for ContainerFamilyGroupNode<'_, Family> {}
