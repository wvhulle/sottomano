use std::collections::{BTreeMap, BTreeSet};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, alignment::Horizontal, widget::Space};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
    },
    indicator_group_identity::NodeName,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch,
    network_connectivity::tailscale_inbound_access::{
        InboundAccessRule, InboundDestination, InboundPorts, TailscaleInboundAccess,
    },
};
use sottomano_toml_config::Config;

use super::{TailnetReadings, running_presence};
use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, PanelItem, PanelNode, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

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

fn this_machine_section(rules: &[InboundAccessRule]) -> Option<Section> {
    let access_by_source = access_grouped_by(rules, |rule| {
        (rule.destination == InboundDestination::ThisMachine).then(|| rule.source_name.clone())
    });
    (!access_by_source.is_empty()).then(|| {
        Section::new(
            "This machine",
            headed_table(
                [ColumnHeading::titled("Ports").align_x(Horizontal::Left)],
                granted_access_rows(&access_by_source),
            ),
        )
    })
}

fn destination_section(
    title: &'static str,
    rules: &[InboundAccessRule],
    destination_name_of: impl Fn(&InboundDestination) -> Option<&String>,
) -> Option<Section> {
    let access_by_destination = access_grouped_by(rules, |rule| {
        destination_name_of(&rule.destination).cloned()
    });
    (!access_by_destination.is_empty()).then(|| {
        Section::new(
            title,
            headed_table(
                [
                    ColumnHeading::titled("Ports").align_x(Horizontal::Left),
                    ColumnHeading::titled("From").align_x(Horizontal::Left),
                ],
                granted_access_rows(&access_by_destination),
            ),
        )
    })
}

fn exit_node_section(rules: &[InboundAccessRule]) -> Option<Section> {
    let exit_node_users: BTreeSet<&str> = rules
        .iter()
        .filter(|rule| rule.destination == InboundDestination::ExitNodeInternet)
        .map(|rule| rule.source_name.as_str())
        .collect();
    (!exit_node_users.is_empty()).then(|| {
        Section::new(
            "Exit node used by",
            SectionWidget::paragraph(exit_node_users.into_iter().collect::<Vec<_>>().join(", ")),
        )
    })
}

fn tailscale_inbound_access_sections(
    tailscale_inbound_access: &TailscaleInboundAccess,
) -> Vec<Section> {
    [
        this_machine_section(&tailscale_inbound_access.rules),
        destination_section(
            "Services hosted here",
            &tailscale_inbound_access.rules,
            |destination| match destination {
                InboundDestination::HostedService { service_name } => Some(service_name),
                InboundDestination::ThisMachine
                | InboundDestination::SubnetRoute { .. }
                | InboundDestination::ExitNodeInternet => None,
            },
        ),
        destination_section(
            "Subnet routes",
            &tailscale_inbound_access.rules,
            |destination| match destination {
                InboundDestination::SubnetRoute { network } => Some(network),
                InboundDestination::ThisMachine
                | InboundDestination::HostedService { .. }
                | InboundDestination::ExitNodeInternet => None,
            },
        ),
        exit_node_section(&tailscale_inbound_access.rules),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub struct InboundAccess {
    pub inbound_access: SubscribedSnapshot<TailscaleInboundAccess>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum InboundAccessMessage {
    Fetched(SnapshotFetch<TailscaleInboundAccess>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for InboundAccessMessage {
    fn from(message: NodeStateMessage) -> Self {
        InboundAccessMessage::State(message)
    }
}

impl InboundAccess {
    pub const NAME: &str = "Reachable from";

    #[must_use]
    pub fn presence(&self, readings: &TailnetReadings) -> Presence {
        running_presence(&readings.tailscale)
    }
}

impl PanelNode for InboundAccess {
    type Message = InboundAccessMessage;
    type FromParent<'parent> = &'parent TailnetReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, InboundAccessMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, InboundAccessMessage> {
            IconGlyph::from(Phosphor::ArrowsInSimple(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(icon_view(config)).view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn update(
        &mut self,
        message: InboundAccessMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<InboundAccessMessage> {
        match message {
            InboundAccessMessage::Fetched(delivery) => {
                self.inbound_access.receive(delivery, clock);
                NodeAction::None
            }
            InboundAccessMessage::State(message) => self.state.update(message, parent_state),
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<InboundAccessMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => snapshot_subscription::<TailscaleInboundAccess>(())
                .map(InboundAccessMessage::Fetched),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for InboundAccess {
    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.inbound_access
                .sections_described_by(tailscale_inbound_access_sections)
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
