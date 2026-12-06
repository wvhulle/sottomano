use sottomano_toml_config::Config;

use self::{
    all_radios::AllMobileRadios, modem_address::ModemAddress, modem_connection::ModemConnection,
    modem_data::ModemData, modem_signal::ModemSignal,
};
use super::interface_address_sections::AddressFamily;
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod all_radios;
mod modem_address;
mod modem_connection;
mod modem_data;
mod modem_signal;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::{
    toggle_mobile_modem, toggle_mobile_radio,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::modem_manager_mobile::{Mobile, MobileModems},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

#[derive(Debug)]
pub enum MobileModemsMessage {
    Snapshot(SnapshotDelivery<MobileModems>),
}

#[derive(Debug, Clone)]
pub enum MobileModemsInteraction {
    ToggleModem(String),
    ToggleAllRadios,
}

#[derive(Default)]
pub struct MobileModemsGroup {
    mobile_modems: SubscribedSnapshot<MobileModems>,
}

impl MobileModemsGroup {
    pub fn subscription(buses: &DesktopBuses) -> Subscription<MobileModemsMessage> {
        snapshot_subscription::<MobileModems>(buses.clone()).map(MobileModemsMessage::Snapshot)
    }

    pub fn update(
        &mut self,
        message: MobileModemsMessage,
        clock: Clock,
    ) -> Task<MobileModemsMessage> {
        match message {
            MobileModemsMessage::Snapshot(delivery) => {
                self.mobile_modems.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: MobileModemsInteraction) -> Task<MobileModemsMessage> {
        match interaction {
            MobileModemsInteraction::ToggleModem(modem_path) => {
                logged_failure_task(format!("toggle modem {modem_path}"), async move {
                    toggle_mobile_modem(&modem_path).await
                })
            }
            MobileModemsInteraction::ToggleAllRadios => {
                logged_failure_task("toggle all mobile radios".to_owned(), toggle_mobile_radio())
            }
        }
    }
}

pub struct MobileModem<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
    pub modem: &'model Mobile,
    pub position: usize,
}

impl<'model> PanelNode<'model> for MobileModem<'model> {
    type Message = MobileModemsMessage;
    type Interaction = MobileModemsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::numbered_from_second(IndicatorGroupFamily::MobileModems.title(), self.position)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::SimCard(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let mobile_modems = self.mobile_modems;
        let modem = self.modem;
        vec![
            ErasedIndicator(ModemSignal {
                mobile_modems,
                modem,
            })
            .into(),
            ErasedIndicator(ModemConnection {
                mobile_modems,
                modem,
            })
            .into(),
            ErasedIndicator(ModemAddress {
                mobile_modems,
                modem,
                family: AddressFamily::Ipv4,
            })
            .into(),
            ErasedIndicator(ModemAddress {
                mobile_modems,
                modem,
                family: AddressFamily::Ipv6,
            })
            .into(),
            ErasedIndicator(ModemData {
                mobile_modems,
                modem,
            })
            .into(),
            ErasedIndicator(AllMobileRadios { mobile_modems }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for MobileModem<'model> {
    type Headline = ErasedIndicator<ModemSignal<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::MobileModems,
            self.modem.modem_path.clone(),
        )
    }

    fn headline(&self) -> ErasedIndicator<ModemSignal<'model>> {
        ErasedIndicator(ModemSignal {
            mobile_modems: self.mobile_modems,
            modem: self.modem,
        })
    }
}

impl MobileModemsGroup {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        self.mobile_modems
            .get()
            .map(|mobile_modems| mobile_modems.modems.as_slice())
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(position, modem)| {
                ErasedGroup(MobileModem {
                    mobile_modems: self,
                    modem,
                    position,
                })
                .into()
            })
            .collect()
    }
}
