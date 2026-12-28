use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
    },
};
use sottomano_system_readings::network_connectivity::tailscale_inbound_access::{
    InboundAccessRule, InboundDestination, InboundPorts, TailscaleInboundAccessSource,
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetIndicatorMessage, TailnetInput, running_presence};

fn inbound_ports_text(ports: &InboundPorts) -> String {
    match ports {
        InboundPorts::All => "all".to_owned(),
        InboundPorts::Single(port) => port.to_string(),
        InboundPorts::Range { first, last } => format!("{first}-{last}"),
    }
}

#[derive(Default)]
struct GrantedAccess {
    ports: BTreeSet<InboundPorts>,
    sources: BTreeSet<String>,
}

impl GrantedAccess {
    fn ports_text(&self) -> String {
        if self.ports.contains(&InboundPorts::All) {
            return inbound_ports_text(&InboundPorts::All);
        }
        self.ports
            .iter()
            .map(inbound_ports_text)
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn sources_text(&self) -> String {
        self.sources.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

struct GrantedAccessRow<'access> {
    row_name: &'access str,
    access: &'access GrantedAccess,
}

impl From<GrantedAccessRow<'_>> for TableRecord<1> {
    fn from(granted_access_row: GrantedAccessRow<'_>) -> Self {
        TableRecord::with_cells(
            granted_access_row.row_name,
            [granted_access_row.access.ports_text().into()],
        )
    }
}

impl From<GrantedAccessRow<'_>> for TableRecord<2> {
    fn from(granted_access_row: GrantedAccessRow<'_>) -> Self {
        TableRecord::with_cells(
            granted_access_row.row_name,
            [
                granted_access_row.access.ports_text().into(),
                granted_access_row.access.sources_text().into(),
            ],
        )
    }
}

fn access_grouped_by(
    rules: &[InboundAccessRule],
    row_name_of: impl Fn(&InboundAccessRule) -> Option<String>,
) -> BTreeMap<String, GrantedAccess> {
    rules
        .iter()
        .filter_map(|rule| row_name_of(rule).map(|row_name| (row_name, rule)))
        .fold(BTreeMap::new(), |mut grouped_access, (row_name, rule)| {
            let access: &mut GrantedAccess = grouped_access.entry(row_name).or_default();
            access.ports.insert(rule.ports.clone());
            access.sources.insert(rule.source_name.clone());
            grouped_access
        })
}

fn granted_access_rows(
    grouped_access: &BTreeMap<String, GrantedAccess>,
) -> impl Iterator<Item = GrantedAccessRow<'_>> {
    grouped_access
        .iter()
        .map(|(row_name, access)| GrantedAccessRow { row_name, access })
}

fn this_machine_section(rules: &[InboundAccessRule]) -> SectionBody {
    let access_by_source = access_grouped_by(rules, |rule| {
        (rule.destination == InboundDestination::ThisMachine).then(|| rule.source_name.clone())
    });
    if access_by_source.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no tailnet member may reach this machine".into()),
        };
    }
    SectionBody::from(headed_table(
        [ColumnHeading::titled("Ports").align_x(Horizontal::Left)],
        granted_access_rows(&access_by_source),
    ))
}

fn destination_section(
    rules: &[InboundAccessRule],
    destination_name_of: impl Fn(&InboundDestination) -> Option<&String>,
) -> SectionBody {
    let access_by_destination = access_grouped_by(rules, |rule| {
        destination_name_of(&rule.destination).cloned()
    });
    if access_by_destination.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("none granted".into()),
        };
    }
    SectionBody::from(headed_table(
        [
            ColumnHeading::titled("Ports").align_x(Horizontal::Left),
            ColumnHeading::titled("From").align_x(Horizontal::Left),
        ],
        granted_access_rows(&access_by_destination),
    ))
}

fn exit_node_section(rules: &[InboundAccessRule]) -> SectionBody {
    let exit_node_users: BTreeSet<&str> = rules
        .iter()
        .filter(|rule| rule.destination == InboundDestination::ExitNodeInternet)
        .map(|rule| rule.source_name.as_str())
        .collect();
    if exit_node_users.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph(
                "no member may use this machine as exit node".into(),
            ),
        };
    }
    SectionBody {
        caption: Caption::Uncaptioned,
        content: SectionContent::Paragraph(
            exit_node_users.into_iter().collect::<Vec<_>>().join(", "),
        ),
    }
}

pub struct InboundAccess {
    pub state: ChildState,
    pub inbound_access: LatestSourceValue<TailscaleInboundAccessSource>,
    pub sections: BTreeMap<InboundAccessSection, SectionNode<InboundAccess>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InboundAccessSection {
    ThisMachine,
    HostedServices,
    SubnetRoutes,
    ExitNodeUsers,
}

impl Default for InboundAccess {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            inbound_access: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    InboundAccessSection::ThisMachine,
                    SectionNode::<InboundAccess>::listed(
                        "This machine",
                        |node, _input, _config, _clock| {
                            node.inbound_access
                                .section(|access| this_machine_section(&access.rules))
                        },
                    ),
                ),
                (
                    InboundAccessSection::HostedServices,
                    SectionNode::<InboundAccess>::listed(
                        "Services hosted here",
                        |node, _input, _config, _clock| {
                            node.inbound_access.section(|access| {
                                destination_section(
                                    &access.rules,
                                    |destination| match destination {
                                        InboundDestination::HostedService { service_name } => {
                                            Some(service_name)
                                        }
                                        InboundDestination::ThisMachine
                                        | InboundDestination::SubnetRoute { .. }
                                        | InboundDestination::ExitNodeInternet => None,
                                    },
                                )
                            })
                        },
                    ),
                ),
                (
                    InboundAccessSection::SubnetRoutes,
                    SectionNode::<InboundAccess>::listed(
                        "Subnet routes",
                        |node, _input, _config, _clock| {
                            node.inbound_access.section(|access| {
                                destination_section(
                                    &access.rules,
                                    |destination| match destination {
                                        InboundDestination::SubnetRoute { network } => {
                                            Some(network)
                                        }
                                        InboundDestination::ThisMachine
                                        | InboundDestination::HostedService { .. }
                                        | InboundDestination::ExitNodeInternet => None,
                                    },
                                )
                            })
                        },
                    ),
                ),
                (
                    InboundAccessSection::ExitNodeUsers,
                    SectionNode::<InboundAccess>::listed(
                        "Exit node used by",
                        |node, _input, _config, _clock| {
                            node.inbound_access
                                .section(|access| exit_node_section(&access.rules))
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for InboundAccess {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Reachable from")
    }
}

impl Index<InboundAccessSection> for InboundAccess {
    type Output = SectionNode<InboundAccess>;

    fn index(&self, section: InboundAccessSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for InboundAccess {
    type ChildKey = InboundAccessSection;
    type Child = SectionNode<InboundAccess>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = InboundAccessSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for InboundAccess {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: TailnetInput<'_>, _clock: Clock) -> Presence {
        running_presence(input.tailscale)
    }

    fn icon<'node>(
        &'node self,
        _input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        IconGlyph::from(Phosphor::ArrowsInSimple(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn update(
        &mut self,
        message: TailnetIndicatorMessage,
        _input: TailnetInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<TailnetIndicatorMessage>> {
        if let TailnetIndicatorMessage::InboundAccess(delivery) = message {
            self.inbound_access.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: TailnetInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<TailnetIndicatorMessage> {
        match liveness {
            Liveness::Open => source_subscription(TailscaleInboundAccessSource)
                .map(TailnetIndicatorMessage::InboundAccess),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
