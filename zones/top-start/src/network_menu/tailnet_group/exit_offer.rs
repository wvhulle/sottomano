use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        ChildState, GestureResponse, IndicatorNode, NodeGestures, NodeValue, PowerGlyph, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_status::{
        ExitNodeOffer, ExitOfferControl, ExitOfferSwitch, Tailscale, TailscaleSource,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    TailnetGroup, TailnetIndicatorMessage, TailnetInput, running_presence,
    tailnet_presses::TailnetPress,
};

const USE_BLOCKS_OFFERING_TEXT: &str = "stop using the exit node first";

fn exit_offer_text(exit_offer: ExitNodeOffer) -> &'static str {
    match exit_offer {
        ExitNodeOffer::NotOffered => "not offered",
        ExitNodeOffer::AwaitingApproval => "offered, awaiting approval",
        ExitNodeOffer::Approved => "offered and approved",
    }
}

fn offer_status_look(tailscale: &LatestSourceValue<TailscaleSource>) -> StatusLook {
    match tailscale.get() {
        Some(Tailscale::Running(tailnet)) => StatusLook::from(tailnet.exit_offer),
        Some(Tailscale::Stopped | Tailscale::Starting) | None => StatusLook::default(),
    }
}

fn exit_offer_section(tailscale: &Tailscale) -> SectionBody {
    let Tailscale::Running(tailnet) = tailscale else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("Tailscale is not running".into()),
        };
    };
    let blocked_entry = match tailnet.offer_control() {
        ExitOfferControl::BlockedByExitNodeInUse => {
            vec![LabeledValue::new("Blocked", USE_BLOCKS_OFFERING_TEXT).level(Severity::Warning)]
        }
        ExitOfferControl::Switchable(_) => Vec::new(),
    };
    SectionBody::from(dictionary_table(
        [LabeledValue::new(
            "Exit node",
            exit_offer_text(tailnet.exit_offer),
        )]
        .into_iter()
        .chain(blocked_entry),
    ))
}

fn offer_position(control: ExitOfferControl) -> PressOffer<SwitchPosition> {
    match control {
        ExitOfferControl::Switchable(ExitOfferSwitch::StopOffering) => {
            PressOffer::Offered(SwitchPosition::On)
        }
        ExitOfferControl::Switchable(ExitOfferSwitch::StartOffering) => {
            PressOffer::Offered(SwitchPosition::Off)
        }
        ExitOfferControl::BlockedByExitNodeInUse => PressOffer::Unoffered,
    }
}

pub struct ExitOffer {
    pub state: ChildState,
    pub sections: BTreeMap<ExitOfferSection, SectionNode<ExitOffer>>,
    pub press_states: PressStates<ExitOffer, SwitchPosition>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExitOfferSection {
    Offer,
}

impl Default for ExitOffer {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ExitOfferSection::Offer,
                SectionNode::<ExitOffer>::listed(
                    TailscaleSource::NAME,
                    |_node, input, _config, _clock| input.tailscale.section(exit_offer_section),
                ),
            )]),
            press_states: PressStates::<ExitOffer, SwitchPosition>::switched(
                |_node, input| match input.tailscale.get() {
                    Some(Tailscale::Running(tailnet)) => offer_position(tailnet.offer_control()),
                    Some(Tailscale::Stopped | Tailscale::Starting) | None => PressOffer::Unoffered,
                },
                SwitchPressTexts {
                    turns_on: "offer this machine as an exit node",
                    turns_off: "stop offering this machine as an exit node",
                },
                |_node, position, _input, _config| GestureResponse::Switches {
                    position,
                    message: TailnetIndicatorMessage::Press(match position {
                        SwitchPosition::On => {
                            TailnetPress::SwitchExitOffer(ExitOfferSwitch::StopOffering)
                        }
                        SwitchPosition::Off => {
                            TailnetPress::SwitchExitOffer(ExitOfferSwitch::StartOffering)
                        }
                    }),
                },
            ),
        }
    }
}

impl Display for ExitOffer {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Offer as exit node")
    }
}

impl Index<ExitOfferSection> for ExitOffer {
    type Output = SectionNode<ExitOffer>;

    fn index(&self, section: ExitOfferSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ExitOffer {
    type ChildKey = ExitOfferSection;
    type Child = SectionNode<ExitOffer>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ExitOfferSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<TailnetGroup> for ExitOffer {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: TailnetInput<'_>, _clock: Clock) -> Presence {
        running_presence(input.tailscale)
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Broadcast(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        status_glyph(
            self.node_glyph(),
            offer_status_look(input.tailscale),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.tailscale).view(config, |tailscale| {
            match tailscale {
                Tailscale::Running(tailnet) => match offer_position(tailnet.offer_control()) {
                    PressOffer::Offered(position) => PowerGlyph::Switch(position).view(config),
                    PressOffer::Unoffered => panel_text(&config.theme.font, "blocked").into(),
                },
                Tailscale::Stopped | Tailscale::Starting => Space::new().into(),
            }
        }))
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
