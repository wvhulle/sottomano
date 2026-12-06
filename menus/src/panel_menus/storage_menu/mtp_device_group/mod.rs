use iced::Element;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_toml_config::Config;

use self::device_storage_row::DeviceStorageRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod device_storage_row;

use iced::{Subscription, Task};
use maud::html;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_notifications::spec_categories::NotificationCategory,
    portable_media_devices::{PortableMediaDevice, PortableMediaDevices},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::event_sounds::PresenceSounds;

use crate::group_indicators::{
    group_notices::{GroupUpdate, ShellNotice},
    indicator_group_interaction::IndicatorGroupInteraction,
    subscribed_snapshot::SubscribedSnapshot,
};

#[derive(Debug)]
pub enum MtpDeviceMessage {
    Snapshot(SnapshotDelivery<PortableMediaDevices>),
}

fn device_group_identity(device: &PortableMediaDevice) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(
        IndicatorGroupFamily::PortableDevice,
        device.instance_key.clone(),
    )
}

fn device_notice(
    device: &PortableMediaDevice,
    summary_text: &'static str,
    category: NotificationCategory,
) -> ShellNotice {
    ShellNotice::new(
        IndicatorGroupFamily::PortableDevice,
        Phosphor::DeviceTablet(Weight::Regular).into(),
        summary_text,
        category,
        IndicatorGroupInteraction::expand_group(device_group_identity(device)),
    )
    .with_body(html! { (device.name) })
}

#[derive(Default)]
pub struct MtpDeviceGroup {
    portable_devices: SubscribedSnapshot<PortableMediaDevices>,
}

impl MtpDeviceGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<MtpDeviceMessage> {
        snapshot_subscription::<PortableMediaDevices>(buses.clone()).map(MtpDeviceMessage::Snapshot)
    }

    pub fn update(
        &mut self,
        message: MtpDeviceMessage,
        clock: Clock,
        sounds: &PresenceSounds,
    ) -> GroupUpdate<MtpDeviceMessage> {
        let MtpDeviceMessage::Snapshot(delivery) = message;
        let baseline = match self.portable_devices.get() {
            Some(portable_devices) => MemberBaseline::Delivered(portable_devices.devices.clone()),
            None => MemberBaseline::Awaiting,
        };
        self.portable_devices.receive(delivery, clock);
        let Some(portable_devices) = self.portable_devices.get() else {
            return GroupUpdate::from(Task::none());
        };
        let changes = membership_changes(&baseline, &portable_devices.devices, |device| {
            device.instance_key.clone()
        });
        let appeared = changes.appeared.iter().map(|device| {
            device_notice(
                device,
                "Device connected",
                NotificationCategory::DeviceAdded,
            )
            .with_sound(&sounds.appeared)
        });
        let disappeared = changes.disappeared.iter().map(|device| {
            device_notice(
                device,
                "Device disconnected",
                NotificationCategory::DeviceRemoved,
            )
            .with_sound(&sounds.disappeared)
        });
        GroupUpdate::from(Task::none()).with_notices(appeared.chain(disappeared))
    }
}

#[derive(Clone, Copy)]
pub struct PortableDeviceNode<'model> {
    pub device: &'model PortableMediaDevice,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> PortableDeviceNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        device_group_identity(self.device)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::Named(self.device.name.clone().into())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            device_storage_row::storage_access_headline(self.device)
                .with_headline_glyph(Phosphor::DeviceTablet(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for PortableDeviceNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let device = self.device;
        device_storage_row::storage_access_rows(device)
            .into_iter()
            .map(|indicator| Box::new(DeviceStorageRow { group, indicator }) as BoxedNode<'model>)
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

impl MtpDeviceGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        self.portable_devices
            .get()
            .map(|portable_devices| portable_devices.devices.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|device| {
                Box::new(PortableDeviceNode {
                    device,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
