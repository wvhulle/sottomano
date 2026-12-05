use std::iter;

use crate::group_indicators::indicator_group_content::IndicatorListing;
mod all_radios_indicator;
mod modem_address_indicator;
mod modem_connection_indicator;
mod modem_data_indicator;
mod modem_signal_indicator;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::{
    toggle_mobile_modem, toggle_mobile_radio,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::modem_manager_mobile::{Mobile, MobileModems},
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};

use crate::group_indicators::{
    indicator_group_content::IndicatorGroupContent, subscribed_snapshot::SubscribedSnapshot,
};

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

    fn modem_group<'view>(
        &'view self,
        modem: &'view Mobile,
        group_title: IndicatorGroupTitle,
    ) -> IndicatorGroupContent<'view> {
        let modem_path = || modem.modem_path.clone();
        let headline_indicator = self
            .modem_signal_row(modem)
            .with_headline_glyph(Phosphor::SimCard(Weight::Regular).into());
        let rows = move || {
            self.modem_connection_rows(modem)
                .into_iter()
                .chain(self.modem_address_rows(modem))
                .chain(self.modem_data_rows(modem))
                .chain(iter::once(self.all_radios_row()))
        };
        IndicatorGroupContent::expandable_instance(
            IndicatorGroupIdentity::durable(IndicatorGroupFamily::MobileModems, modem_path()),
            group_title,
            headline_indicator,
            move || {
                IndicatorListing::Listed(
                    iter::once(self.modem_signal_row(modem))
                        .chain(rows())
                        .collect(),
                )
            },
        )
    }

    #[must_use]
    pub fn group_contents(&self) -> Vec<IndicatorGroupContent<'_>> {
        self.mobile_modems
            .get()
            .map(|mobile_modems| mobile_modems.modems.as_slice())
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(position, modem)| {
                self.modem_group(
                    modem,
                    IndicatorGroupTitle::numbered_from_second(
                        IndicatorGroupFamily::MobileModems.title(),
                        position,
                    ),
                )
            })
            .collect()
    }
}
