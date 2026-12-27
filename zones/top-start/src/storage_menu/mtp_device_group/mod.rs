use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use maud::html;
use sottomano_panel_nodes::{
    group_indicators::{
        group_notices::ShellNotice,
        node_tree::{
            BusLink, CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage,
            RestoredStates, panel_node::PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::{
    Source,
    portable_media_devices::{
        PortableMediaDevice, PortableMediaDevices, PortableMediaDevicesSource,
    },
    system_protocol_clients::dbus_desktop_buses::SessionBus,
};
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

use self::portable_device_card::{PortableDeviceCard, PortableDeviceMessage};

mod device_access;
mod portable_device_card;

fn device_group_identity(device: &PortableMediaDevice) -> IndicatorGroupKey {
    IndicatorGroupKey::durable(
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
        GroupMenuMessage::expand_group(device_group_identity(device)),
    )
    .with_body(html! { (device.name) })
}

fn instance_action(
    instance_key: &str,
    action: NodeAction<PortableDeviceMessage>,
) -> NodeAction<MtpDeviceMessage> {
    let instance_key = instance_key.to_owned();
    action.map(move |message| MtpDeviceMessage::Instance(instance_key.clone(), message))
}

pub struct MtpDeviceGroup {
    pub portable_devices: LatestSourceValue<PortableMediaDevicesSource>,
    pub cards: BTreeMap<String, PortableDeviceCard>,
    pub stored: RestoredStates,
    pub session_bus: BusLink<SessionBus>,
}

#[derive(Debug, Clone)]
pub enum MtpDeviceMessage {
    Discovered(Result<PortableMediaDevices, <PortableMediaDevicesSource as Source>::SourceError>),
    Instance(String, PortableDeviceMessage),
    Shared(NodeStateMessage),
}

impl Default for MtpDeviceGroup {
    fn default() -> Self {
        Self {
            session_bus: BusLink::Connecting,
            portable_devices: LatestSourceValue::default(),
            cards: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
        }
    }
}

impl MtpDeviceGroup {
    fn reconcile_cards(&mut self, config: &Config, clock: Clock) -> NodeAction<MtpDeviceMessage> {
        let Some(portable_devices) = self.portable_devices.get() else {
            return NodeAction::None;
        };
        self.cards.retain(|instance_key, _card| {
            portable_devices
                .devices
                .iter()
                .any(|device| device.instance_key == *instance_key)
        });
        let fresh_keys: Vec<String> = portable_devices
            .devices
            .iter()
            .filter(|device| !self.cards.contains_key(&device.instance_key))
            .map(|device| device.instance_key.clone())
            .collect();
        let stored = &self.stored;
        let cards = &mut self.cards;
        let reconciled = portable_devices.devices.iter().map(|device| {
            let card = cards.entry(device.instance_key.clone()).or_insert_with(|| {
                PortableDeviceCard::new(device.clone(), device_group_identity(device))
            });
            let restored = match (stored, fresh_keys.contains(&device.instance_key)) {
                (RestoredStates::Restored(stored), true) => card.update(
                    PortableDeviceMessage::State(NodeStateMessage::Restore(stored.clone())),
                    &self.portable_devices,
                    config,
                    clock,
                ),
                (RestoredStates::Restored(_) | RestoredStates::Unrestored, _) => NodeAction::None,
            };
            card.reconcile_indicators(device.clone());
            instance_action(&device.instance_key, restored)
        });
        NodeAction::Batch(reconciled.collect())
    }

    fn membership_notices(
        &self,
        baseline: &MemberBaseline<PortableMediaDevice>,
        config: &Config,
    ) -> Vec<ShellNotice> {
        let Some(portable_devices) = self.portable_devices.get() else {
            return Vec::new();
        };
        let sounds = &config.panel_menus.storage.portable_device.sounds;
        let changes = membership_changes(baseline, &portable_devices.devices, |device| {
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
        appeared.chain(disappeared).collect()
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, MtpDeviceMessage>> {
        self.cards
            .values()
            .map(|card| {
                let instance_key = card.device.instance_key.clone();
                CascadeGroup::with_rows_when_open(
                    card.state.key.clone(),
                    card.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.portable_devices,
                    ),
                    open_submenus,
                    || card.rows_view(&self.portable_devices, config, clock, layout),
                )
                .map(move |message| MtpDeviceMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        group_key: &IndicatorGroupKey,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        match self
            .cards
            .values()
            .find(|card| card.state.key == *group_key)
        {
            Some(card) => card.card(&self.portable_devices, row, config, clock),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<String> for MtpDeviceGroup {
    type Output = PortableDeviceCard;

    fn index(&self, instance_key: String) -> &Self::Output {
        &self.cards[&instance_key]
    }
}

impl Display for MtpDeviceGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::PortableDevice.title())
    }
}

impl PanelNode for MtpDeviceGroup {
    type ChildKey = String;
    type Child = PortableDeviceCard;
    type ChildMessage = PortableDeviceMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<PortableMediaDevicesSource>;
    type Message = MtpDeviceMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.cards.keys().cloned()
    }
}

impl MtpDeviceGroup {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, MtpDeviceMessage> {
        let layout = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => layout,
            DrawPlacement::PanelItem => {
                return Row::with_children(self.cards.values().map(|card| {
                    let instance_key = card.device.instance_key.clone();
                    card.view(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        &self.portable_devices,
                    )
                    .map(move |message| MtpDeviceMessage::Instance(instance_key.clone(), message))
                }))
                .into();
            }
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        Column::with_children(self.cards.values().map(|card| {
            let instance_key = card.device.instance_key.clone();
            card.view(
                config,
                clock,
                DrawPlacement::GroupRow(layout),
                &self.portable_devices,
            )
            .map(move |message| MtpDeviceMessage::Instance(instance_key.clone(), message))
        }))
        .into()
    }

    pub fn update(
        &mut self,
        message: MtpDeviceMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MtpDeviceMessage> {
        match message {
            MtpDeviceMessage::Discovered(delivery) => {
                let baseline = match self.portable_devices.get() {
                    Some(portable_devices) => {
                        MemberBaseline::Delivered(portable_devices.devices.clone())
                    }
                    None => MemberBaseline::Awaiting,
                };
                self.portable_devices.receive(delivery, clock);
                let reconciled = self.reconcile_cards(config, clock);
                let notices = self.membership_notices(&baseline, config);
                NodeAction::Batch(
                    once(reconciled)
                        .chain(notices.into_iter().map(NodeAction::Notify))
                        .collect(),
                )
            }
            MtpDeviceMessage::Instance(instance_key, message) => {
                match self.cards.get_mut(&instance_key) {
                    Some(card) => instance_action(
                        &instance_key,
                        card.update(message, &self.portable_devices, config, clock),
                    ),
                    None => NodeAction::None,
                }
            }
            MtpDeviceMessage::Shared(shared) => {
                self.session_bus.adopt(&shared);

                self.stored.update(&shared);
                let restore = PortableDeviceMessage::State(shared);
                NodeAction::Batch(
                    self.cards
                        .values_mut()
                        .map(|card| {
                            let instance_key = card.device.instance_key.clone();
                            instance_action(
                                &instance_key,
                                card.update(restore.clone(), &self.portable_devices, config, clock),
                            )
                        })
                        .collect(),
                )
            }
        }
    }

    pub fn subscription(&self) -> Subscription<MtpDeviceMessage> {
        self.session_bus
            .subscription(|session_bus| {
                source_subscription(PortableMediaDevicesSource { session_bus })
            })
            .map(MtpDeviceMessage::Discovered)
    }
}
