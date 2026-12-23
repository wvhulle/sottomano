use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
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
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
    },
};
use sottomano_system_readings::network_connectivity::tailscale_exit_nodes::{
    ExitNodeChoices, ExitNodeLanAccess, TailscaleExitNodes, TailscaleExitNodesSource,
};
use sottomano_toml_config::Config;

use super::tailnet_presses::{TailnetPress, TailnetRowMessage};

pub fn lan_access_entry(exit_node_choices: &ExitNodeChoices) -> LabeledValue {
    LabeledValue::new(
        "Local network",
        match exit_node_choices.lan_access {
            ExitNodeLanAccess::Allowed => "stays reachable through an exit node",
            ExitNodeLanAccess::Blocked => "unreachable through an exit node",
        },
    )
}

pub fn running_exit_node_choices(
    exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
) -> Option<&ExitNodeChoices> {
    match exit_nodes.get()? {
        TailscaleExitNodes::Running(exit_node_choices) => Some(exit_node_choices),
        TailscaleExitNodes::NotRunning => None,
    }
}

pub struct ExitLanAccess {
    pub state: IndicatorState,
}

impl ExitLanAccess {
    pub const NAME: &str = "LAN while exiting";
}

impl PanelNode for ExitLanAccess {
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
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: match exit_node_choices.lan_access {
                    ExitNodeLanAccess::Allowed => "cut local network access through exit nodes",
                    ExitNodeLanAccess::Blocked => "keep local network access through exit nodes",
                }
                .into(),
                response: GestureResponse::Switches {
                    position: exit_node_choices.lan_access.into(),
                    message: TailnetRowMessage::Press(TailnetPress::SwitchExitRouting(
                        exit_node_choices.lan_access_switch(),
                    )),
                },
            }],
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
        fn value_view<'node>(
            config: &'node Config,
            exit_nodes: &'node LatestSourceValue<TailscaleExitNodesSource>,
            gestures: &NodeGestures<'node, TailnetRowMessage>,
        ) -> Element<'node, TailnetRowMessage> {
            NodeValue::from(exit_nodes).view(config, |_| gestures.power_glyph().view(config))
        }

        fn icon_view<'node>(
            config: &Config,
            exit_nodes: &LatestSourceValue<TailscaleExitNodesSource>,
        ) -> Element<'node, TailnetRowMessage> {
            let look = match running_exit_node_choices(exit_nodes) {
                Some(exit_node_choices) => {
                    StatusLook::from(SwitchPosition::from(exit_node_choices.lan_access))
                }
                None => StatusLook::default(),
            };
            status_glyph(
                Phosphor::HouseLine(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent))
                        .value(value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    icon_view(config, from_parent),
                    value_view(config, from_parent, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent, &gestures),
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

impl CardedNode for ExitLanAccess {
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
        let exit_nodes = from_parent;
        let sections = [exit_nodes.section(|exit_nodes| match exit_nodes {
            TailscaleExitNodes::Running(exit_node_choices) => {
                SectionBody::from(dictionary_table([lan_access_entry(exit_node_choices)]))
            }
            TailscaleExitNodes::NotRunning => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("Tailscale is not running".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
