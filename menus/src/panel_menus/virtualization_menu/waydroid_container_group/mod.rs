use std::{borrow::Cow, future::Future, marker::PhantomData};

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
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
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

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{
            ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode, Press, Refresh, SharedSource,
        },
        pressed_row::PressedRow,
        source_placeholder::SourcePlaceholder,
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
    fn waydroid_nodes<'model>(
        &'model self,
        shown: ShownWaydroid<'model>,
    ) -> Vec<ErasedNode<'model>> {
        let container = ErasedIndicator(PressedRow {
            row: WaydroidContainerIndicator { shown },
            left_click: self
                .container_switch
                .switch_press(WaydroidContainerInteraction::ContainerSwitchPressed),
        })
        .into();
        if shown.container() == ContainerRunState::Stopped {
            return vec![container];
        }
        let session_press = match shown.state() {
            WaydroidState::Session { .. } => Press::Switches {
                position: SwitchPosition::On,
                does: STOP_SESSION_HINT,
                interaction: WaydroidContainerInteraction::StopSession,
            },
            WaydroidState::ContainerOnly | WaydroidState::Absent => Press::Switches {
                position: SwitchPosition::Off,
                does: START_SESSION_HINT,
                interaction: WaydroidContainerInteraction::StartSession,
            },
        };
        vec![
            container,
            ErasedIndicator(PressedRow {
                row: WaydroidSessionIndicator {
                    state: shown.state(),
                },
                left_click: session_press,
            })
            .into(),
        ]
    }
}

impl<'model> PanelNode<'model> for &'model WaydroidContainerGroup {
    type Message = PanelMenusMessage;
    type Interaction = WaydroidContainerInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::WaydroidContainer.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(IconGlyph::SimpleIcon(SimpleIcon::Android))
    }

    fn source(&self, _config: &Config) -> Subscription<PanelMenusMessage> {
        WaydroidContainerGroup::listing_sources()
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let waydroid = *self;
        let rows = if let Some(readout) = waydroid.detail.get() {
            waydroid.waydroid_nodes(ShownWaydroid::Detailed(readout))
        } else if let Some(listing) = waydroid.listing.get() {
            waydroid.waydroid_nodes(ShownWaydroid::Listed(listing))
        } else {
            vec![
                ErasedIndicator(SourcePlaceholder {
                    snapshot: &waydroid.listing,
                    glyph: IconGlyph::SimpleIcon(SimpleIcon::Android),
                    refresh: Refresh::Unrefreshable,
                    source: PhantomData,
                })
                .into(),
            ]
        };
        rows.into_iter()
            .chain([SharedSource::listed("WaydroidContainer rows", move || {
                waydroid.container_sources()
            })])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model WaydroidContainerGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::WaydroidContainer)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::WaydroidContainer.title()),
            status: self.shown_status_look(),
        })
    }
}
