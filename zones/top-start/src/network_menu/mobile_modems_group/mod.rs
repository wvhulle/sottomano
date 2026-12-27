use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::{self, Display, Formatter},
    mem::take,
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, RestoredStates,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{modem_manager_mobile, network_manager_proxies::RadioPower},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::mobile_modem::{MobileModemGroup, MobileModemMessage};

mod all_radios;
pub mod mobile_modem;
mod modem_address;
mod modem_connection;
mod modem_data;
mod modem_signal;

pub struct MobileModems {
    pub discovery: LatestSourceValue<modem_manager_mobile::MobileModemsSource>,
    pub modems: BTreeMap<String, MobileModemGroup>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum MobileModemsMessage {
    Discovered(
        Result<
            modem_manager_mobile::MobileModems,
            <modem_manager_mobile::MobileModemsSource as Source>::SourceError,
        >,
    ),
    Instance(String, MobileModemMessage),
    Shared(NodeStateMessage),
}

impl Default for MobileModems {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            discovery: LatestSourceValue::default(),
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
                            &self.discovery,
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

    fn forwarded_to_instances(
        &mut self,
        shared: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MobileModemsMessage> {
        NodeAction::Batch(
            self.modems
                .iter_mut()
                .map(|(modem_path, modem)| {
                    let modem_path = modem_path.clone();
                    modem
                        .update(
                            MobileModemMessage::State(shared.clone()),
                            &self.discovery,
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
                        kept.modem = modem.clone();
                        kept.any_radio_power = any_radio_power;
                        kept
                    }
                    None => MobileModemGroup::new(
                        name,
                        modem.clone(),
                        any_radio_power,
                        &self.system_bus,
                    ),
                };
                (modem.modem_path.clone(), group)
            })
            .collect();
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, MobileModemsMessage>> {
        self.modems
            .iter()
            .map(|(modem_path, instance)| {
                let instance_key = modem_path.clone();
                CascadeGroup::with_rows_when_open(
                    instance.state.key.clone(),
                    instance.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.discovery,
                    ),
                    open_submenus,
                    || instance.rows_view(&self.discovery, config, clock, layout),
                )
                .map(move |message| MobileModemsMessage::Instance(instance_key.clone(), message))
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
            .modems
            .values()
            .find(|modem| modem.state.key == *group_key)
        {
            Some(modem) => modem.card(&self.discovery, row, config, clock),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<String> for MobileModems {
    type Output = MobileModemGroup;

    fn index(&self, instance_key: String) -> &Self::Output {
        &self.modems[&instance_key]
    }
}

impl Display for MobileModems {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::MobileModems.title())
    }
}

impl PanelNode for MobileModems {
    type ChildKey = String;
    type Child = MobileModemGroup;
    type ChildMessage = MobileModemMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<modem_manager_mobile::MobileModemsSource>;
    type Message = MobileModemsMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.modems.keys().cloned()
    }
}

impl MobileModems {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, MobileModemsMessage> {
        let instance_views = self.modems.iter().map(|(modem_path, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
                        DrawPlacement::GroupRow(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    &self.discovery,
                )
                .map(move |message| MobileModemsMessage::Instance(modem_path.clone(), message))
        });
        match placement {
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    pub fn update(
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
                    .update(message, &self.discovery, config, clock)
                    .map(move |message| MobileModemsMessage::Instance(modem_path.clone(), message))
            }
            MobileModemsMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, config, clock)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<MobileModemsMessage> {
        self.system_bus
            .subscription(|system_bus| {
                source_subscription(modem_manager_mobile::MobileModemsSource { system_bus })
            })
            .map(MobileModemsMessage::Discovered)
    }
}
