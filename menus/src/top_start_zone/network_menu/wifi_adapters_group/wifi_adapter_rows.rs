use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::wifi_adapter::{WifiAdapterGroup, WifiAdapterMessage};
use crate::{
    group_indicators::node_tree::{IndicatorState, NodeCard, NodePlace, PanelNode, Presence},
    top_start_zone::network_menu::interface_address_sections::AddressFamily,
};

impl WifiAdapterGroup {
    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, WifiAdapterMessage>) -> Placed,
    ) -> Vec<Placed> {
        let readings = &self.readings;
        let input = self.row_input(place);
        let signal_row = shown(&self.signal.state).then(|| {
            placed(
                &self.signal.state,
                self.signal
                    .view(config, clock, input)
                    .map(WifiAdapterMessage::Signal),
            )
        });
        let connection_row = (self.connection.presence(readings) == Presence::Listed
            && shown(&self.connection.state))
        .then(|| {
            placed(
                &self.connection.state,
                self.connection
                    .view(config, clock, input)
                    .map(WifiAdapterMessage::Connection),
            )
        });
        let address_rows = [&self.ipv4_address, &self.ipv6_address]
            .into_iter()
            .filter(|address| {
                address.presence(readings) == Presence::Listed && shown(&address.state)
            })
            .map(|address| match address.family {
                AddressFamily::Ipv4 => placed(
                    &address.state,
                    address
                        .view(config, clock, input)
                        .map(WifiAdapterMessage::Ipv4Address),
                ),
                AddressFamily::Ipv6 => placed(
                    &address.state,
                    address
                        .view(config, clock, input)
                        .map(WifiAdapterMessage::Ipv6Address),
                ),
            });
        let dns_row = (self.dns.presence(readings) == Presence::Listed && shown(&self.dns.state))
            .then(|| {
                placed(
                    &self.dns.state,
                    self.dns
                        .view(config, clock, input)
                        .map(WifiAdapterMessage::Dns),
                )
            });
        let all_radios_row = shown(&self.all_radios.state).then(|| {
            placed(
                &self.all_radios.state,
                self.all_radios
                    .view(config, clock, input)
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

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WifiAdapterMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_| true,
            IndicatorState::menu_item,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, row: &NodeName) -> NodeCard {
        let headline_name = self.signal.name();
        let row = self.state.headline_row(row, &headline_name);
        let readings = &self.readings;
        let input = self.row_input(NodePlace::PanelItem);
        match row {
            name if *name == self.signal.name() => NodeCard::described(
                self.signal.sections(readings),
                &self.signal.gestures(config, input),
            ),
            name if *name == self.connection.name() => NodeCard::described(
                self.connection.sections(readings),
                &self.connection.gestures(config, input),
            ),
            name if *name == self.ipv4_address.name() => NodeCard::described(
                self.ipv4_address.sections(readings),
                &self.ipv4_address.gestures(config, input),
            ),
            name if *name == self.ipv6_address.name() => NodeCard::described(
                self.ipv6_address.sections(readings),
                &self.ipv6_address.gestures(config, input),
            ),
            name if *name == self.dns.name() => NodeCard::described(
                self.dns.sections(readings),
                &self.dns.gestures(config, input),
            ),
            name if *name == self.all_radios.name() => NodeCard::described(
                self.all_radios.sections(readings),
                &self.all_radios.gestures(config, input),
            ),
            _ => NodeCard {
                sections: Vec::new(),
                press_actions: Vec::new(),
            },
        }
    }
}
