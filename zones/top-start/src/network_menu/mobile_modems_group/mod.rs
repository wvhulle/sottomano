use std::{
    collections::{BTreeMap, BTreeSet},
    iter::once,
    mem::take,
    sync::Arc,
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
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
            Arc<modem_manager_mobile::MobileModems>,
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
                            config,
                            clock,
                            (),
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
                        .update(MobileModemMessage::State(shared.clone()), config, clock, ())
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
    ) -> Vec<CascadeGroup<'node, MobileModemsMessage>> {
        self.modems
            .iter()
            .map(|(modem_path, instance)| {
                let instance_key = modem_path.clone();
                CascadeGroup {
                    identity: instance.state.identity.clone(),
                    header: instance.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        &self.discovery,
                        (),
                    ),
                    rows: instance.rows_view(&self.discovery, config, clock, layout),
                }
                .map(move |message| MobileModemsMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        self.modems
            .values()
            .find(|modem| modem.state.identity == *identity)
            .and_then(|modem| modem.card(&self.discovery, config, row, clock))
    }
}

impl PanelNode for MobileModems {
    type Message = MobileModemsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MobileModemsMessage> {
        let instance_views = self.modems.iter().map(|(modem_path, instance)| {
            instance
                .view(
                    config,
                    clock,
                    match placement {
                        DrawPlacement::MenuRow(layout) => DrawPlacement::MenuHeader(layout),
                        DrawPlacement::MenuHeader(_)
                        | DrawPlacement::PanelItem
                        | DrawPlacement::Handle(_) => placement,
                    },
                    &self.discovery,
                    (),
                )
                .map(move |message| MobileModemsMessage::Instance(modem_path.clone(), message))
        });
        match placement {
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(instance_views).into()
            }
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(instance_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: MobileModemsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MobileModemsMessage> {
        match message {
            MobileModemsMessage::Discovered(delivery) => {
                self.discovery.receive_pushed(delivery);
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
                    .update(message, config, clock, ())
                    .map(move |message| MobileModemsMessage::Instance(modem_path.clone(), message))
            }
            MobileModemsMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.restored.update(&shared);
                self.forwarded_to_instances(&shared, config, clock)
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<MobileModemsMessage> {
        Subscription::batch(
            once(
                self.system_bus
                    .subscription(|bus| {
                        pushed_subscription(modem_manager_mobile::MobileModemsSource {
                            system_bus: bus,
                        })
                    })
                    .map(MobileModemsMessage::Discovered),
            )
            .chain(self.modems.iter().map(|(modem_path, modem)| {
                modem
                    .subscription(config, ())
                    .with(modem_path.clone())
                    .map(|(modem_path, message)| MobileModemsMessage::Instance(modem_path, message))
            })),
        )
    }
}
