mod waydroid_row;
use std::{borrow::Cow, future::Future};

use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{own_bus_snapshot_subscription, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::HoverCard},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::{
    sink_write_errors::GuestPowerError,
    waydroid_container::{start_waydroid_session, stop_waydroid_session},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    backing_service_availability::Availability,
    container_run_state::ContainerRunState,
    systemd_units_journal::{ScopedSystemdUnit, SystemdUnitScope},
    waydroid_container::{WaydroidListing, WaydroidProbe, WaydroidReadout, WaydroidState},
};
use sottomano_toml_config::Config;

use self::waydroid_row::WaydroidRow;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::{SwitchPosition, SwitchPresses},
        unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};

mod waydroid_status_indicators;

use self::waydroid_status_indicators::{
    ShownWaydroid, WaydroidContainerIndicator, WaydroidSessionIndicator,
};

const WAYDROID_CONTAINER_UNIT: &str = "waydroid-container.service";
const START_SESSION_HINT: &str = "start the Android session";
const STOP_SESSION_HINT: &str = "stop the Android session";
const CONTAINER_SWITCH_FACE: UnitSwitchFace = UnitSwitchFace {
    name: Cow::Borrowed("Android container"),
    icon: Phosphor::Package(Weight::Regular),
    presses: SwitchPresses {
        turning_on: "start the Android container",
        turning_off: "stop the Android container",
    },
};

pub struct WaydroidContainerGroup {
    probe: SubscribedSnapshot<WaydroidProbe>,
    listing: SubscribedSnapshot<WaydroidListing>,
    detail: SubscribedSnapshot<WaydroidReadout>,
    container_switch: UnitSwitch,
}

impl Default for WaydroidContainerGroup {
    fn default() -> Self {
        Self {
            probe: SubscribedSnapshot::default(),
            listing: SubscribedSnapshot::default(),
            detail: SubscribedSnapshot::default(),
            container_switch: UnitSwitch::new(
                ScopedSystemdUnit {
                    scope: SystemdUnitScope::SystemWide,
                    unit_name: WAYDROID_CONTAINER_UNIT.to_owned(),
                },
                CONTAINER_SWITCH_FACE,
            ),
        }
    }
}

#[derive(Debug)]
pub enum WaydroidContainerMessage {
    Probe(SnapshotDelivery<WaydroidProbe>),
    Listing(SnapshotDelivery<WaydroidListing>),
    Readout(SnapshotDelivery<WaydroidReadout>),
    ContainerSwitch(UnitSwitchMessage),
    SessionChangeRefused(GuestPowerError),
}

#[derive(Debug, Clone, Copy)]
pub enum WaydroidContainerInteraction {
    ContainerSwitchPressed,
    StartSession,
    StopSession,
}

fn refused_session_change(
    session_change: impl Future<Output = Result<(), GuestPowerError>> + Send + 'static,
) -> Task<WaydroidContainerMessage> {
    Task::future(async move { session_change.await.err() })
        .and_then(|refusal| Task::done(WaydroidContainerMessage::SessionChangeRefused(refusal)))
}

impl WaydroidContainerGroup {
    pub fn subscription(&self) -> Subscription<WaydroidContainerMessage> {
        snapshot_subscription::<WaydroidProbe>(()).map(WaydroidContainerMessage::Probe)
    }

    fn listing_sources() -> Subscription<PanelMenusMessage> {
        own_bus_snapshot_subscription::<WaydroidListing, ()>((), |buses, ()| buses)
            .map(WaydroidContainerMessage::Listing)
            .map(PanelMenusMessage::from)
    }

    fn container_sources(&self) -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            own_bus_snapshot_subscription::<WaydroidReadout, ()>((), |buses, ()| buses)
                .map(WaydroidContainerMessage::Readout),
            self.container_switch
                .own_bus_subscription()
                .map(WaydroidContainerMessage::ContainerSwitch),
        ])
        .map(PanelMenusMessage::from)
    }

    pub fn update(
        &mut self,
        message: WaydroidContainerMessage,
        clock: Clock,
    ) -> Task<WaydroidContainerMessage> {
        match message {
            WaydroidContainerMessage::Probe(delivery) => {
                self.probe.receive(delivery, clock);
                Task::none()
            }
            WaydroidContainerMessage::Listing(delivery) => {
                self.listing.receive(delivery, clock);
                Task::none()
            }
            WaydroidContainerMessage::Readout(delivery) => {
                self.detail.receive(delivery, clock);
                Task::none()
            }
            WaydroidContainerMessage::ContainerSwitch(switch_message) => self
                .container_switch
                .update(switch_message, clock)
                .map(WaydroidContainerMessage::ContainerSwitch),
            WaydroidContainerMessage::SessionChangeRefused(refusal) => {
                tracing::warn!(%refusal, "waydroid session change refused");
                Task::none()
            }
        }
    }

    pub fn interact(
        &mut self,
        interaction: WaydroidContainerInteraction,
    ) -> Task<WaydroidContainerMessage> {
        match interaction {
            WaydroidContainerInteraction::ContainerSwitchPressed => self
                .container_switch
                .press()
                .map(WaydroidContainerMessage::ContainerSwitch),
            WaydroidContainerInteraction::StartSession => {
                refused_session_change(start_waydroid_session())
            }
            WaydroidContainerInteraction::StopSession => {
                refused_session_change(stop_waydroid_session())
            }
        }
    }

    fn stamped_card(&self, shown: ShownWaydroid<'_>, body: Vec<Section>) -> Vec<Section> {
        match shown {
            ShownWaydroid::Detailed(_) => self.detail.hover_card_with(body),
            ShownWaydroid::Listed(_) => self.listing.hover_card_with(body),
        }
    }

    fn container_indicator<'view>(
        &'view self,
        shown: ShownWaydroid<'view>,
    ) -> GroupIndicator<'view> {
        let row = WaydroidContainerIndicator { shown }
            .indicator()
            .with_hover_card(Box::new(move |_| {
                self.stamped_card(shown, WaydroidContainerIndicator { shown }.hover_card())
            }));
        match self.container_switch.activity() {
            Some(_) => self
                .container_switch
                .attach_switch_press(row, WaydroidContainerInteraction::ContainerSwitchPressed),
            None => row.inert_switch(match shown.container() {
                ContainerRunState::Running => SwitchPosition::On,
                ContainerRunState::Stopped => SwitchPosition::Off,
            }),
        }
    }

    fn indicator_rows(&self) -> Vec<GroupIndicator<'_>> {
        if let Some(readout) = self.detail.get() {
            return self.waydroid_indicators(ShownWaydroid::Detailed(readout));
        }
        self.listing.indicator_rows(
            |listing| self.waydroid_indicators(ShownWaydroid::Listed(listing)),
            IconGlyph::SimpleIcon(SimpleIcon::Android),
        )
    }

    fn waydroid_indicators<'view>(
        &'view self,
        shown: ShownWaydroid<'view>,
    ) -> Vec<GroupIndicator<'view>> {
        let container_indicator = self.container_indicator(shown);
        if shown.container() == ContainerRunState::Stopped {
            return vec![container_indicator];
        }
        let session_indicator = WaydroidSessionIndicator {
            state: shown.state(),
        }
        .indicator()
        .with_hover_card(Box::new(move |_| {
            self.stamped_card(
                shown,
                WaydroidSessionIndicator {
                    state: shown.state(),
                }
                .hover_card(),
            )
        }));
        let session_indicator = match shown.state() {
            WaydroidState::Session { .. } => session_indicator.on_switch_press(
                SwitchPosition::On,
                STOP_SESSION_HINT,
                WaydroidContainerInteraction::StopSession,
            ),
            WaydroidState::ContainerOnly | WaydroidState::Absent => session_indicator
                .on_switch_press(
                    SwitchPosition::Off,
                    START_SESSION_HINT,
                    WaydroidContainerInteraction::StartSession,
                ),
        };
        vec![container_indicator, session_indicator]
    }
}

impl WaydroidContainerGroup {
    fn shown_status_look(&self) -> StatusLook {
        if self
            .probe
            .get()
            .is_some_and(|probe| probe.container_availability == Availability::Available)
        {
            StatusLook::default()
        } else {
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            }
        }
    }
}

impl WaydroidContainerGroup {
    fn group_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.indicator_rows()
    }
}

#[derive(Clone, Copy)]
pub struct WaydroidContainerGroupNode<'model> {
    pub waydroid_container: &'model WaydroidContainerGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> WaydroidContainerGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::WaydroidContainer)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::WaydroidContainer.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::WaydroidContainer,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::WaydroidContainer.title(),
                IconGlyph::SimpleIcon(SimpleIcon::Android),
            )
            .with_status_look(self.waydroid_container.shown_status_look()),
        )
    }
}

impl<'model> PanelNode<'model> for WaydroidContainerGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        WaydroidContainerGroup::listing_sources()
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
            .waydroid_container
            .group_rows()
            .into_iter()
            .map(|indicator| Box::new(WaydroidRow { group, indicator }) as BoxedNode<'model>)
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: "WaydroidContainer rows",
                },
                liveness: Liveness::Pinned,
                subscribe: move || group.waydroid_container.container_sources(),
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
