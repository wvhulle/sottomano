use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
    mem::take,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{modem_manager_mobile, network_manager_proxies::RadioPower},
};
use sottomano_toml_config::Config;

use self::mobile_modem::{MobileModemGroup, MobileModemMessage};
use super::discovery_freshness::DiscoveryFreshness;
use crate::group_indicators::{
    node_tree::{
        CascadeGroup, NodeAction, NodeCard, NodeFeed, NodePlace, NodeStateMessage, PanelNode,
        RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

mod all_radios;
pub mod mobile_modem;
mod modem_address;
mod modem_connection;
mod modem_data;
mod modem_signal;

pub struct MobileModems {
    pub discovery: SubscribedSnapshot<modem_manager_mobile::MobileModems>,
    pub modems: BTreeMap<String, MobileModemGroup>,
    pub restored: RestoredStates,
}

#[derive(Debug, Clone)]
pub enum MobileModemsMessage {
    Discovered(SnapshotDelivery<modem_manager_mobile::MobileModems>),
    Instance(String, MobileModemMessage),
    Shared(NodeStateMessage),
}

impl Default for MobileModems {
    fn default() -> Self {
        Self {
            discovery: SubscribedSnapshot::default(),
            modems: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
        }
    }
}

impl MobileModems {
    fn restored_instances(
        &mut self,
        restoring: impl Fn(&str) -> bool,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MobileModemsMessage> {
        let RestoredStates::Restored(stored) = &self.restored else {
            return NodeAction::None;
        };
        NodeAction::Batch(
            self.modems
                .iter_mut()
                .filter(|(modem_path, _)| restoring(modem_path))
                .map(|(modem_path, modem)| {
                    let modem_path = modem_path.clone();
                    modem
                        .update(
                            MobileModemMessage::State(NodeStateMessage::Restore(stored.clone())),
                            config,
                            clock,
                        )
                        .map(move |message| {
                            MobileModemsMessage::Instance(modem_path.clone(), message)
                        })
                })
                .collect(),
        )
    }

    fn reconcile(&mut self) {
        let Some(mobile_modems) = self.discovery.get() else {
            self.modems.clear();
            return;
        };
        let any_radio_power = if mobile_modems
            .modems
            .iter()
            .any(|modem| modem.radio_power() == RadioPower::On)
        {
            RadioPower::On
        } else {
            RadioPower::Off
        };
        let freshness = DiscoveryFreshness::from(&self.discovery);
        let mut previous = take(&mut self.modems);
        self.modems = mobile_modems
            .modems
            .iter()
            .enumerate()
            .map(|(position, modem)| {
                let name = NodeName::numbered_from_second(
                    IndicatorGroupFamily::MobileModems.title(),
                    position,
                );
                let group = match previous.remove(&modem.modem_path) {
                    Some(mut kept) => {
                        kept.name = name;
                        kept.readings.modem = modem.clone();
                        kept.readings.any_radio_power = any_radio_power;
                        kept.readings.freshness = freshness;
                        kept
                    }
                    None => MobileModemGroup::new(name, modem.clone(), any_radio_power, freshness),
                };
                (modem.modem_path.clone(), group)
            })
            .collect();
    }

    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, MobileModemsMessage>> {
        self.modems
            .iter()
            .map(|(modem_path, instance)| {
                let instance_key = modem_path.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: instance.rows_view(config, clock, layout),
                }
                .map(move |message| MobileModemsMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    pub fn card(
        &self,
        config: &Config,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
    ) -> NodeCard {
        self.modems
            .values()
            .find(|modem| modem.state.identity == *identity)
            .map(|modem| modem.card(config, row))
            .unwrap_or_else(|| NodeCard {
                sections: Vec::new(),
                press_actions: Vec::new(),
            })
    }
}

impl PanelNode for MobileModems {
    type Message = MobileModemsMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, MobileModemsMessage> {
        let instance_views = self.modems.iter().map(|(modem_path, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match place {
                        NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
                        NodePlace::MenuHeader(_) | NodePlace::PanelItem | NodePlace::Handle(_) => {
                            place
                        }
                    },
                )
                .map(move |message| MobileModemsMessage::Instance(modem_path.clone(), message))
        });
        match place {
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(instance_views).into()
            }
            NodePlace::PanelItem | NodePlace::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: MobileModemsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MobileModemsMessage> {
        match message {
            MobileModemsMessage::Discovered(delivery) => {
                self.discovery.receive(delivery, clock);
                let kept_modems: BTreeSet<String> = self.modems.keys().cloned().collect();
                self.reconcile();
                self.restored_instances(
                    |modem_path| !kept_modems.contains(modem_path),
                    config,
                    clock,
                )
            }
            MobileModemsMessage::Instance(modem_path, message) => {
                let Some(modem) = self.modems.get_mut(&modem_path) else {
                    return NodeAction::None;
                };
                modem
                    .update(message, config, clock)
                    .map(move |message| MobileModemsMessage::Instance(modem_path.clone(), message))
            }
            MobileModemsMessage::Shared(shared) => {
                self.restored.update(&shared);
                self.restored_instances(|_| true, config, clock)
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<MobileModemsMessage> {
        Subscription::batch(
            once(
                NodeFeed::own_bus::<modem_manager_mobile::MobileModems>(
                    |buses, ()| buses,
                    MobileModemsMessage::Discovered,
                )
                .subscription(),
            )
            .chain(self.modems.iter().map(|(modem_path, modem)| {
                modem
                    .subscription(config)
                    .with(modem_path.clone())
                    .map(|(modem_path, message)| MobileModemsMessage::Instance(modem_path, message))
            })),
        )
    }
}
