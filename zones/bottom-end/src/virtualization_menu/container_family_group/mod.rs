use std::collections::BTreeMap;

use sottomano_panel_nodes::group_indicators::node_tree::{
    GroupNode, ListedIndicator, group_state_changed, replace_indicators,
};
use sottomano_surfaces::menu_handles::menu_group_keys::VirtualizationGroupKey;

use crate::virtualization_menu::VirtualizationMenu;
mod family_member;
use std::{
    fmt::{self, Debug, Display, Formatter},
    future::{Future, ready},
    ops::Index,
};

use iced::{Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, DrawPlacement, GroupHeadline, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, NodeValue,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{latest_source_value::LatestSourceValue, value_cells::LabeledValue},
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::guest_indicators::GuestName,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_commands::sink_write_errors::GuestPowerError;
use sottomano_system_readings::Source;
use sottomano_toml_config::Config;

pub use self::family_member::{FamilyMember, FamilyReadings, MemberLabel, MemberReading};
use crate::virtualization_menu::guest_power::{
    GuestPower, GuestPowerMessage, PowerPressText, power_change_task,
};

pub trait ContainerFamily: Debug + Clone + Send + Sized + 'static {
    type Probe: Source;
    type Listings: Source;
    type Detail: Source;
    type Member: Clone + 'static;
    type PowerRequest: Debug + Clone + Send + 'static;

    const FAMILY: IndicatorGroupFamily;
    const DETAIL_TITLE: &'static str;
    const POWER_PRESSES: &'static [PowerPressText];

    fn discovered_glyph() -> IconGlyph;

    fn probe_subscription() -> Subscription<ContainerFamilyMessage<Self>>;

    fn listings_subscription() -> Subscription<ContainerFamilyMessage<Self>>;

    fn detail_subscription() -> Subscription<ContainerFamilyMessage<Self>>;

    fn receive_probe(
        probe: &mut LatestSourceValue<Self::Probe>,
        outcome: Result<<Self::Probe as Source>::Value, <Self::Probe as Source>::SourceError>,
        clock: Clock,
    );

    fn receive_listings(
        listings: &mut LatestSourceValue<Self::Listings>,
        outcome: Result<<Self::Listings as Source>::Value, <Self::Listings as Source>::SourceError>,
        clock: Clock,
    );

    fn receive_detail(
        detail: &mut LatestSourceValue<Self::Detail>,
        outcome: Result<<Self::Detail as Source>::Value, <Self::Detail as Source>::SourceError>,
        clock: Clock,
    );

    fn running_count(probe: &<Self::Probe as Source>::Value) -> usize;

    fn members(
        listings: &<Self::Listings as Source>::Value,
        detail: &LatestSourceValue<Self::Detail>,
    ) -> Vec<Self::Member>;

    fn member_name(member: &Self::Member) -> String;

    fn member_glyph(_member: &Self::Member) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn member_look(_member: &Self::Member) -> StatusLook {
        StatusLook::default()
    }

    fn member_label(member: &Self::Member) -> MemberLabel;

    fn member_reading(member: &Self::Member) -> MemberReading;

    fn member_entries(member: &Self::Member, clock: Clock) -> Vec<LabeledValue>;

    fn member_power(member: &Self::Member) -> GuestPower<Self::PowerRequest>;

    fn stop(
        request: Self::PowerRequest,
    ) -> impl Future<Output = Result<(), GuestPowerError>> + Send + 'static;

    fn start(request: Self::PowerRequest) -> NodeAction<ChildEvent<GuestPowerMessage>> {
        NodeAction::Run(power_change_task(
            ready(Err(GuestPowerError::StartUnsupported {
                group_name: Self::FAMILY.title(),
                request: format!("{request:?}"),
            })),
            |refusal| ChildEvent::Node(GuestPowerMessage::PowerRefused(refusal)),
        ))
    }
}

pub struct ContainerFamilyGroup<Family: ContainerFamily> {
    pub probe: LatestSourceValue<Family::Probe>,
    pub listings: LatestSourceValue<Family::Listings>,
    pub detail: LatestSourceValue<Family::Detail>,
    pub indicators: BTreeMap<GuestName, Box<dyn IndicatorNode<ContainerFamilyGroup<Family>>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ContainerFamilyMessage<Family: ContainerFamily> {
    Probe(Result<<Family::Probe as Source>::Value, <Family::Probe as Source>::SourceError>),
    Listings(
        Result<<Family::Listings as Source>::Value, <Family::Listings as Source>::SourceError>,
    ),
    Detail(Result<<Family::Detail as Source>::Value, <Family::Detail as Source>::SourceError>),
    Indicator(KeyedChildEvent<GuestName, GuestPowerMessage>),
    State(NodeStateMessage),
}

impl<Family: ContainerFamily> Default for ContainerFamilyGroup<Family> {
    fn default() -> Self {
        Self {
            probe: LatestSourceValue::default(),
            listings: LatestSourceValue::default(),
            detail: LatestSourceValue::default(),
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl<Family: ContainerFamily> From<KeyedChildEvent<GuestName, GuestPowerMessage>>
    for ContainerFamilyMessage<Family>
{
    fn from(event: KeyedChildEvent<GuestName, GuestPowerMessage>) -> Self {
        ContainerFamilyMessage::Indicator(event)
    }
}

impl<Family: ContainerFamily> From<NodeStateMessage> for ContainerFamilyMessage<Family> {
    fn from(message: NodeStateMessage) -> Self {
        ContainerFamilyMessage::State(message)
    }
}

impl<Family: ContainerFamily> Index<GuestName> for ContainerFamilyGroup<Family> {
    type Output = dyn IndicatorNode<ContainerFamilyGroup<Family>>;

    fn index(&self, key: GuestName) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl<Family: ContainerFamily> PanelNode for ContainerFamilyGroup<Family> {
    type ChildKey = GuestName;
    type Child = dyn IndicatorNode<ContainerFamilyGroup<Family>>;
    type ChildMessage = GuestPowerMessage;
    type ChildInput<'parent> = FamilyReadings<'parent, Family>;
    type Message = ContainerFamilyMessage<Family>;

    fn child_keys(&self) -> impl Iterator<Item = GuestName> {
        self.indicators.keys().cloned()
    }
}

impl<Family: ContainerFamily> Display for ContainerFamilyGroup<Family> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(Family::FAMILY.title())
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

    const fn family_readings(&self) -> FamilyReadings<'_, Family> {
        FamilyReadings {
            listings: &self.listings,
            detail: &self.detail,
        }
    }

    fn reconcile_members(&mut self, group_key: VirtualizationGroupKey) {
        let Some(listings) = self.listings.get() else {
            return;
        };
        let members = Family::members(listings, &self.detail)
            .into_iter()
            .map(|member| {
                (
                    GuestName::from(Family::member_name(&member)),
                    FamilyMember::<Family>::shown(member),
                )
            })
            .collect();
        replace_indicators(&mut self.indicators, members, &group_key, &self.state);
    }
}

impl<Family: ContainerFamily> GroupNode for ContainerFamilyGroup<Family> {
    type Parent = VirtualizationMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                Family::discovered_glyph(),
                "Each guest",
                FamilyMember::<Family>::listed_sections(),
            )
            .pressed(&FamilyMember::<Family>::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> FamilyReadings<'_, Family> {
        self.family_readings()
    }

    fn node_glyph(&self) -> IconGlyph {
        Family::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(
                Family::discovered_glyph(),
                self.status_look(),
                config.theme.font.icon_size_px,
            ),
            value: HeadlineValue::Shown(
                NodeValue::from(&self.listings).view(config, |_reading| Space::new().into()),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &VirtualizationGroupKey,
        message: ContainerFamilyMessage<Family>,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ContainerFamilyMessage<Family>> {
        match message {
            ContainerFamilyMessage::Probe(delivery) => {
                Family::receive_probe(&mut self.probe, delivery, clock);
                NodeAction::None
            }
            ContainerFamilyMessage::Listings(delivery) => {
                Family::receive_listings(&mut self.listings, delivery, clock);
                self.reconcile_members(*group_key);
                NodeAction::None
            }
            ContainerFamilyMessage::Detail(delivery) => {
                Family::receive_detail(&mut self.detail, delivery, clock);
                self.reconcile_members(*group_key);
                NodeAction::None
            }
            ContainerFamilyMessage::Indicator(KeyedChildEvent { key, event }) => {
                let family_readings = FamilyReadings {
                    listings: &self.listings,
                    detail: &self.detail,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    family_readings,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            ContainerFamilyMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: (),
        _config: &Config,
    ) -> Subscription<ContainerFamilyMessage<Family>> {
        let (listings, detail) = match self
            .liveness_among(self.child_keys(), &self.state)
            .min(self.state.liveness())
        {
            Liveness::Open => (
                Family::listings_subscription(),
                Family::detail_subscription(),
            ),
            Liveness::Shown => (Family::listings_subscription(), Subscription::none()),
            Liveness::Closed => (Subscription::none(), Subscription::none()),
        };
        Subscription::batch([Family::probe_subscription(), listings, detail])
    }
}
