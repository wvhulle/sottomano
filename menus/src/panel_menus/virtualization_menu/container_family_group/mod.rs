use crate::group_indicators::panel_node::ErasedIndicator;
mod family_member;

use std::{
    fmt::Debug,
    future::{Future, ready},
    marker::PhantomData,
};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::icon_glyph::IconGlyph,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::{SnapshotDelivery, SnapshotSource};
use sottomano_toml_config::Config;

pub use self::family_member::{FamilyMember, RowPower};
use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{ErasedNode, IndicatorGroup, PanelNode, Refresh, SharedSource},
        source_placeholder::SourcePlaceholder,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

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

    fn listing_nodes(listings: &Self::Listings) -> Vec<ErasedNode<'_>>;

    fn detail_nodes(detail: &Self::Detail) -> Vec<ErasedNode<'_>>;

    fn stopped_nodes(_listings: &Self::Listings) -> Vec<ErasedNode<'_>> {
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
}

fn refused_power_change<Family: ContainerFamily>(
    power_change: impl Future<Output = Result<(), GuestPowerError>> + Send + 'static,
) -> Task<ContainerFamilyMessage<Family>> {
    Task::future(async move { power_change.await.err() })
        .and_then(|refusal| Task::done(ContainerFamilyMessage::PowerChangeRefused(refusal)))
}

impl<'model, Family: ContainerFamily> PanelNode<'model> for &'model ContainerFamilyGroup<Family>
where
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
{
    type Message = ContainerFamilyMessage<Family>;
    type Interaction = ContainerFamilyInteraction<Family>;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Family::FAMILY.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Family::group_glyph())
    }

    fn source(&self, _config: &Config) -> Subscription<ContainerFamilyMessage<Family>> {
        snapshot_subscription::<Family::Listings>(()).map(ContainerFamilyMessage::Listings)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let details_source = SharedSource::listed("container details", || {
            snapshot_subscription::<Family::Detail>(())
                .map(ContainerFamilyMessage::<Family>::Detail)
                .map(Into::into)
        });
        let stopped = self
            .listings
            .get()
            .map(|listings| Family::stopped_nodes(listings))
            .unwrap_or_default();
        let detail_nodes = self
            .detail
            .get()
            .map(|detail| Family::detail_nodes(detail))
            .unwrap_or_default();
        let running = match self.listings.get() {
            _ if !detail_nodes.is_empty() => detail_nodes,
            Some(listings) => Family::listing_nodes(listings),
            None => vec![
                ErasedIndicator(SourcePlaceholder {
                    snapshot: &self.listings,
                    glyph: Family::group_glyph(),
                    refresh: Refresh::Unrefreshable,
                    source: PhantomData,
                })
                .into(),
            ],
        };
        running
            .into_iter()
            .chain(stopped)
            .chain([details_source])
            .collect()
    }
}

impl<'model, Family: ContainerFamily> IndicatorGroup<'model>
    for &'model ContainerFamilyGroup<Family>
where
    ContainerFamilyInteraction<Family>: Into<IndicatorGroupInteraction>,
    ContainerFamilyMessage<Family>: Into<PanelMenusMessage>,
{
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(Family::FAMILY)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(Family::FAMILY.title()),
            status: match self.probe.get() {
                Some(probe) if Family::running_count(probe) > 0 => StatusLook::default(),
                Some(_) | None => StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            },
        })
    }
}
