use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeValue, PanelItem, PanelNode, Presence,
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
        themed_text::panel_text,
    },
};
use sottomano_system_readings::network_connectivity::tailscale_status::{
    ExitNodeOffer, ExitOfferControl, ExitOfferSwitch, Tailscale,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    running_presence,
    tailnet_presses::{TailnetPress, TailnetRowMessage},
};

const USE_BLOCKS_OFFERING_TEXT: &str = "stop using the exit node first";

fn exit_offer_text(exit_offer: ExitNodeOffer) -> &'static str {
    match exit_offer {
        ExitNodeOffer::NotOffered => "not offered",
        ExitNodeOffer::AwaitingApproval => "offered, awaiting approval",
        ExitNodeOffer::Approved => "offered and approved",
    }
}

fn offer_status_look(tailscale: &LatestSourceValue<Tailscale>) -> StatusLook {
    match tailscale.get() {
        Some(Tailscale::Running(tailnet)) => StatusLook::from(tailnet.exit_offer),
        Some(Tailscale::Stopped | Tailscale::Starting) | None => StatusLook::default(),
    }
}

pub struct ExitOffer {
    pub state: IndicatorState,
}

impl ExitOffer {
    pub const NAME: &str = "Offer as exit node";

    pub fn presence(&self, tailscale: &LatestSourceValue<Tailscale>) -> Presence {
        running_presence(tailscale)
    }
}

impl PanelNode for ExitOffer {
    type Message = TailnetRowMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<Tailscale>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, TailnetRowMessage> {
        let tailscale = from_parent;
        let Some(Tailscale::Running(tailnet)) = tailscale.get() else {
            return NodeGestures::default();
        };
        NodeGestures {
            gestures: match tailnet.offer_control() {
                ExitOfferControl::Switchable(exit_offer_switch @ ExitOfferSwitch::StopOffering) => {
                    vec![NodeGesture {
                        gesture: MouseGesture::LeftClick,
                        does: "stop offering this machine as an exit node".into(),
                        response: GestureResponse::Switches {
                            position: SwitchPosition::On,
                            message: TailnetRowMessage::Press(TailnetPress::SwitchExitOffer(
                                exit_offer_switch,
                            )),
                        },
                    }]
                }
                ExitOfferControl::Switchable(
                    exit_offer_switch @ ExitOfferSwitch::StartOffering,
                ) => {
                    vec![NodeGesture {
                        gesture: MouseGesture::LeftClick,
                        does: "offer this machine as an exit node".into(),
                        response: GestureResponse::Switches {
                            position: SwitchPosition::Off,
                            message: TailnetRowMessage::Press(TailnetPress::SwitchExitOffer(
                                exit_offer_switch,
                            )),
                        },
                    }]
                }
                ExitOfferControl::BlockedByExitNodeInUse => Vec::new(),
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
        fn value_view<'node>(
            config: &'node Config,
            tailscale: &'node LatestSourceValue<Tailscale>,
            gestures: &NodeGestures<'node, TailnetRowMessage>,
        ) -> Element<'node, TailnetRowMessage> {
            NodeValue::from(tailscale).view(config, |tailscale| match tailscale {
                Tailscale::Running(tailnet) => match tailnet.offer_control() {
                    ExitOfferControl::Switchable(_) => gestures.power_glyph().view(config),
                    ExitOfferControl::BlockedByExitNodeInUse => {
                        panel_text(&config.theme.font, "blocked").into()
                    }
                },
                Tailscale::Stopped | Tailscale::Starting => Space::new().into(),
            })
        }

        fn icon_view<'node>(
            config: &Config,
            tailscale: &LatestSourceValue<Tailscale>,
        ) -> Element<'node, TailnetRowMessage> {
            status_glyph(
                Phosphor::Broadcast(Weight::Regular).into(),
                offer_status_look(tailscale),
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

impl CardedNode for ExitOffer {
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
        let tailscale = from_parent;
        let sections = [tailscale.section(|tailscale| {
            let Tailscale::Running(tailnet) = tailscale else {
                return SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph("Tailscale is not running".into()),
                };
            };
            let blocked_entry = match tailnet.offer_control() {
                ExitOfferControl::BlockedByExitNodeInUse => vec![
                    LabeledValue::new("Blocked", USE_BLOCKS_OFFERING_TEXT).level(Severity::Warning),
                ],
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
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
