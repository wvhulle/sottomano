use iced::Element;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;
use sottomano_toml_config::Config;

use self::{
    all_radios_row::AllRadiosRow, modem_address_row::ModemAddressRow,
    modem_connection_row::ModemConnectionRow, modem_data_row::ModemDataRow,
    modem_signal_row::ModemSignalRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod all_radios_row;
mod modem_address_row;
mod modem_connection_row;
mod modem_data_row;
mod modem_signal_row;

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

#[derive(Clone, Copy)]
pub struct MobileModemNode<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
    pub modem: &'model Mobile,
    pub position: usize,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> MobileModemNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::MobileModems,
            self.modem.modem_path.clone(),
        )
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::numbered_from_second(
            IndicatorGroupFamily::MobileModems.title(),
            self.position,
        )
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.mobile_modems
                .modem_signal_row(self.modem)
                .with_headline_glyph(Phosphor::SimCard(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for MobileModemNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let mobile_modems = self.mobile_modems;
        let modem = self.modem;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [mobile_modems.modem_signal_row(modem)]
            .into_iter()
            .map(|indicator| Box::new(ModemSignalRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                mobile_modems
                    .modem_connection_rows(modem)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ModemConnectionRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                mobile_modems
                    .modem_address_rows(modem)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ModemAddressRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                mobile_modems
                    .modem_data_rows(modem)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ModemDataRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                [mobile_modems.all_radios_row()]
                    .into_iter()
                    .map(|indicator| {
                        Box::new(AllRadiosRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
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

impl MobileModemsGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        self.mobile_modems
            .get()
            .map(|mobile_modems| mobile_modems.modems.as_slice())
            .unwrap_or_default()
            .iter()
            .enumerate()
            .map(|(position, modem)| {
                Box::new(MobileModemNode {
                    mobile_modems: self,
                    modem,
                    position,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
