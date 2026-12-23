use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::network_connectivity::{
    tailscale_exit_nodes::{
        ExitNodeChoices, ExitNodeControl, ExitNodeOption, ExitNodeReachability,
        TailscaleExitNodesSource,
    },
    tailscale_status::ExitNodeUse,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    exit_lan_access::{lan_access_entry, running_exit_node_choices},
    tailnet_presses::{TailnetPress, TailnetRowMessage},
};
use crate::network_menu::tailnet_group::TailscaleExitNodes;

const OFFERING_BLOCKS_USE_TEXT: &str = "stop offering this machine as an exit node first";

pub struct ExitNodeChoice {
    pub option: ExitNodeOption,
    pub state: IndicatorState,
}

impl ExitNodeChoice {
    pub fn row_name(option: &ExitNodeOption) -> NodeName {
        NodeName::Named(format!("Exit via {}", option.name).into())
    }

    fn status_section(&self, exit_node_choices: &ExitNodeChoices) -> SectionBody {
        let reachability_entry = match self.option.reachability {
            ExitNodeReachability::Online => LabeledValue::new("State", "online"),
            ExitNodeReachability::OfflineSince(last_seen) => {
                LabeledValue::new("Last seen", ValueCell::RelativeMoment(last_seen))
            }
            ExitNodeReachability::OfflineNeverSeen => LabeledValue::new("State", "offline"),
        };
        let blocked_entry = match exit_node_choices.control_for_option(&self.option) {
            ExitNodeControl::BlockedByOffering => vec![
                LabeledValue::new("Blocked", OFFERING_BLOCKS_USE_TEXT).level(Severity::Warning),
            ],
            ExitNodeControl::Switchable(_) | ExitNodeControl::Offline => Vec::new(),
        };
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new("Exit node", self.option.name.as_str()),
                LabeledValue::new("IP", self.option.ip.as_str()),
                reachability_entry,
                LabeledValue::new(
                    "In use",
                    match self.option.node_use {
                        ExitNodeUse::InUse => "yes",
                        ExitNodeUse::Unused => "no",
                    },
                ),
                lan_access_entry(exit_node_choices),
            ]
            .into_iter()
            .chain(blocked_entry),
        ))
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, TailnetRowMessage> {
        status_glyph(
            Phosphor::SignOut(Weight::Regular).into(),
            StatusLook::from(SwitchPosition::from(self.option.node_use)),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        exit_nodes: &'node LatestSourceValue<TailscaleExitNodesSource>,
        gestures: &NodeGestures<'node, TailnetRowMessage>,
    ) -> Element<'node, TailnetRowMessage> {
        NodeValue::from(exit_nodes).view(config, |_| {
            let Some(exit_node_choices) = running_exit_node_choices(exit_nodes) else {
                return Space::new().into();
            };
            match exit_node_choices.control_for_option(&self.option) {
                ExitNodeControl::Switchable(_) => gestures.power_glyph().view(config),
                ExitNodeControl::BlockedByOffering => {
                    panel_text(&config.theme.font, "blocked").into()
                }
                ExitNodeControl::Offline => panel_text(&config.theme.font, "offline").into(),
            }
        })
    }
}

impl PanelNode for ExitNodeChoice {
    type Message = TailnetRowMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<TailscaleExitNodesSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, TailnetRowMessage> {
        let exit_nodes = from_parent;
        let Some(exit_node_choices) = running_exit_node_choices(exit_nodes) else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: match exit_node_choices.control_for_option(&self.option) {
                ExitNodeControl::Switchable(exit_routing_switch) => vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: match self.option.node_use {
                        ExitNodeUse::InUse => "stop using the exit node",
                        ExitNodeUse::Unused => "use the exit node",
                    }
                    .into(),
                    response: GestureResponse::Switches {
                        position: self.option.node_use.into(),
                        message: TailnetRowMessage::Press(TailnetPress::SwitchExitRouting(
                            exit_routing_switch,
                        )),
                    },
                }],
                ExitNodeControl::BlockedByOffering | ExitNodeControl::Offline => Vec::new(),
            },
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TailnetRowMessage> {
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    self.icon_view(config),
                    self.value_view(config, from_parent, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent, &gestures),
        }
    }

    fn update(
        &mut self,
        message: TailnetRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TailnetRowMessage> {
        match message {
            TailnetRowMessage::Press(_) => NodeAction::None,
            TailnetRowMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for ExitNodeChoice {
    fn name(&self) -> NodeName {
        Self::row_name(&self.option)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let exit_nodes = from_parent;
        let sections = [exit_nodes.section(|exit_nodes| match exit_nodes {
            TailscaleExitNodes::Running(exit_node_choices) => {
                self.status_section(exit_node_choices)
            }
            TailscaleExitNodes::NotRunning => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("Tailscale is not running".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
