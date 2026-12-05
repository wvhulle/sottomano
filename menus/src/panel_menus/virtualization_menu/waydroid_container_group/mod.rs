use std::{borrow::Cow, future::Future};

use iced::{Subscription, Task};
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
    hover_cards::hover_card_body::Section,
    indicator_group_identity::IndicatorGroupFamily,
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

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{IndicatorGroupContent, IndicatorListing},
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::{SwitchPosition, SwitchPresses},
        unit_switch::{UnitSwitch, UnitSwitchFace, UnitSwitchMessage},
    },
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

    #[must_use]
    pub fn group_content(&self) -> IndicatorGroupContent<'_> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::WaydroidContainer,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::WaydroidContainer.title(),
                IconGlyph::SimpleIcon(SimpleIcon::Android),
            )
            .with_status_look(self.shown_status_look()),
            move || self.indicator_listing(),
        )
        .with_sources(|_| Self::listing_sources())
        .with_row_sources(move |_| self.container_sources())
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

    fn indicator_listing(&self) -> IndicatorListing<'_> {
        if let Some(readout) = self.detail.get() {
            return IndicatorListing::Listed(
                self.waydroid_indicators(ShownWaydroid::Detailed(readout)),
            );
        }
        self.listing.indicator_listing(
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
