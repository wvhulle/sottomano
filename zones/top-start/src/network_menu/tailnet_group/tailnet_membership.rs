use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, PowerGlyph,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{MouseGesture, latest_source_value::LatestSourceValue},
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_status::{
        OnlinePeers, Tailscale, TailscaleSource, TailscaleSwitch,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    TailnetGroup, TailnetIndicatorMessage, TailnetInput,
    membership_sections::{
        KeyExpiryUrgency, key_expiry_urgency, online_peers_section, tailscale_section,
    },
    tailnet_presses::TailnetPress,
};

fn membership_status_look(
    tailscale: &LatestSourceValue<TailscaleSource>,
    clock: Clock,
) -> StatusLook {
    match tailscale.get() {
        Some(Tailscale::Stopped) => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        Some(Tailscale::Starting) => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        Some(Tailscale::Running(tailnet))
            if !tailnet.health_warnings.is_empty()
                || key_expiry_urgency(tailnet.key_expiry, clock)
                    == KeyExpiryUrgency::ExpiresSoon =>
        {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        }
        Some(Tailscale::Running(_)) | None => StatusLook::default(),
    }
}

fn tailscale_position(tailscale: &Tailscale) -> SwitchPosition {
    match tailscale.switch() {
        TailscaleSwitch::Up => SwitchPosition::Off,
        TailscaleSwitch::Down => SwitchPosition::On,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MembershipPressState {
    Unread,
    Switchable(SwitchPosition),
}

fn admin_console_press() -> PressNode<TailscaleMembership, MembershipPressState> {
    PressNode {
        gesture: MouseGesture::RightClick,
        does: "open the Tailscale admin console",
        respond: |_node, _state, _input, _config| {
            GestureResponse::Sends(TailnetIndicatorMessage::Press(
                TailnetPress::OpenAdminConsole,
            ))
        },
    }
}

pub struct TailscaleMembership {
    pub state: ChildState,
    pub sections: BTreeMap<TailscaleMembershipSection, SectionNode<TailscaleMembership>>,
    pub press_states: PressStates<TailscaleMembership, MembershipPressState>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailscaleMembershipSection {
    Tailnet,
    OnlinePeers,
}

impl Default for TailscaleMembership {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    TailscaleMembershipSection::Tailnet,
                    SectionNode::<TailscaleMembership>::listed(
                        TailscaleSource::NAME,
                        |_node, input, _config, clock| {
                            input
                                .tailscale
                                .section(|tailscale| tailscale_section(tailscale, clock))
                        },
                    ),
                ),
                (
                    TailscaleMembershipSection::OnlinePeers,
                    SectionNode::<TailscaleMembership>::listed(
                        "Online peers",
                        |_node, input, _config, _clock| {
                            input.tailscale.section(|tailscale| {
                                online_peers_section(&OnlinePeers::from(tailscale))
                            })
                        },
                    ),
                ),
            ]),
            press_states: PressStates {
                current: |_node, input| {
                    PressOffer::Offered(match input.tailscale.get() {
                        Some(tailscale) => {
                            MembershipPressState::Switchable(tailscale_position(tailscale))
                        }
                        None => MembershipPressState::Unread,
                    })
                },
                presses: BTreeMap::from([
                    (MembershipPressState::Unread, vec![admin_console_press()]),
                    (
                        MembershipPressState::Switchable(SwitchPosition::On),
                        vec![
                            PressNode {
                                gesture: MouseGesture::LeftClick,
                                does: "turn Tailscale off",
                                respond: |_node, _state, _input, _config| {
                                    GestureResponse::Switches {
                                        position: SwitchPosition::On,
                                        message: TailnetIndicatorMessage::Press(
                                            TailnetPress::SwitchTailscale(TailscaleSwitch::Down),
                                        ),
                                    }
                                },
                            },
                            admin_console_press(),
                        ],
                    ),
                    (
                        MembershipPressState::Switchable(SwitchPosition::Off),
                        vec![
                            PressNode {
                                gesture: MouseGesture::LeftClick,
                                does: "turn Tailscale on",
                                respond: |_node, _state, _input, _config| {
                                    GestureResponse::Switches {
                                        position: SwitchPosition::Off,
                                        message: TailnetIndicatorMessage::Press(
                                            TailnetPress::SwitchTailscale(TailscaleSwitch::Up),
                                        ),
                                    }
                                },
                            },
                            admin_console_press(),
                        ],
                    ),
                ]),
            },
        }
    }
}

impl Display for TailscaleMembership {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(TailscaleSource::NAME)
    }
}

impl Index<TailscaleMembershipSection> for TailscaleMembership {
    type Output = SectionNode<TailscaleMembership>;

    fn index(&self, section: TailscaleMembershipSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for TailscaleMembership {
    type ChildKey = TailscaleMembershipSection;
    type Child = SectionNode<TailscaleMembership>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = TailscaleMembershipSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for TailscaleMembership {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Plugs(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            membership_status_look(input.tailscale, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        NodeValue::from(input.tailscale).controlled_view(config, |tailscale_status| {
            let switch = PowerGlyph::Switch(tailscale_position(tailscale_status)).view(config);
            match tailscale_status {
                Tailscale::Running(tailnet) if !tailnet.online.is_empty() => {
                    ControlledValue::Controlled {
                        reading: panel_text(
                            &config.theme.font,
                            format!("{} online", tailnet.online.len()),
                        )
                        .into(),
                        control: switch,
                    }
                }
                Tailscale::Running(_) | Tailscale::Stopped | Tailscale::Starting => {
                    ControlledValue::Uncontrolled(switch)
                }
            }
        })
    }

    fn gestures<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, TailnetIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
