use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, IndicatorState, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::network_connectivity::wifi_connection::Wifi;
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterMessage};
use crate::network_menu::interface_address_sections::AddressFamily;

impl WifiAdapterGroup {
    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        discovery: &'node LatestSourceValue<Wifi>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, WifiAdapterMessage>) -> Placed,
    ) -> Vec<Placed> {
        let row_input = self.row_input(discovery);
        let input = self.row_input(discovery);
        let signal_row = shown(&self.signal.state).then(|| {
            placed(
                &self.signal.state,
                self.signal
                    .view(config, clock, place, input, &self.state)
                    .map(WifiAdapterMessage::Signal),
            )
        });
        let connection_row = (self.connection.presence(row_input) == Presence::Listed
            && shown(&self.connection.state))
        .then(|| {
            placed(
                &self.connection.state,
                self.connection
                    .view(config, clock, place, input, &self.state)
                    .map(WifiAdapterMessage::Connection),
            )
        });
        let address_rows = [&self.ipv4_address, &self.ipv6_address]
            .into_iter()
            .filter(|address| {
                address.presence(row_input) == Presence::Listed && shown(&address.state)
            })
            .map(|address| match address.family {
                AddressFamily::Ipv4 => placed(
                    &address.state,
                    address
                        .view(config, clock, place, input, &self.state)
                        .map(WifiAdapterMessage::Ipv4Address),
                ),
                AddressFamily::Ipv6 => placed(
                    &address.state,
                    address
                        .view(config, clock, place, input, &self.state)
                        .map(WifiAdapterMessage::Ipv6Address),
                ),
            });
        let dns_row = (self.dns.presence(row_input) == Presence::Listed && shown(&self.dns.state))
            .then(|| {
                placed(
                    &self.dns.state,
                    self.dns
                        .view(config, clock, place, input, &self.state)
                        .map(WifiAdapterMessage::Dns),
                )
            });
        let all_radios_row = shown(&self.all_radios.state).then(|| {
            placed(
                &self.all_radios.state,
                self.all_radios
                    .view(config, clock, place, input, &self.state)
                    .map(WifiAdapterMessage::AllRadios),
            )
        });
        signal_row
            .into_iter()
            .chain(connection_row)
            .chain(address_rows)
            .chain(dns_row)
            .chain(all_radios_row)
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        discovery: &'node LatestSourceValue<Wifi>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WifiAdapterMessage>> {
        self.placed_rows(
            discovery,
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        discovery: &LatestSourceValue<Wifi>,
        config: &Config,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        let headline_name = self.signal.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = self.row_input(discovery);
        match row {
            name if *name == self.signal.name() => {
                Some(self.signal.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.connection.name() => {
                Some(
                    self.connection
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.ipv4_address.name() => {
                Some(
                    self.ipv4_address
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.ipv6_address.name() => {
                Some(
                    self.ipv6_address
                        .hover_card(config, clock, input, &self.state),
                )
            }
            name if *name == self.dns.name() => {
                Some(self.dns.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.all_radios.name() => {
                Some(
                    self.all_radios
                        .hover_card(config, clock, input, &self.state),
                )
            }
            _ => None,
        }
    }
}
