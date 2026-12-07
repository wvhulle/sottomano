use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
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
    TailnetReadings, running_presence,
    tailnet_presses::{TailnetPress, TailnetRowMessage},
};
use crate::group_indicators::{
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeValue, PanelItem, PanelNode, PlacedReading, Presence,
    },
    toggle_control::SwitchPosition,
};

const USE_BLOCKS_OFFERING_TEXT: &str = "stop using the exit node first";

fn exit_offer_text(exit_offer: ExitNodeOffer) -> &'static str {
    match exit_offer {
        ExitNodeOffer::NotOffered => "not offered",
        ExitNodeOffer::AwaitingApproval => "offered, awaiting approval",
        ExitNodeOffer::Approved => "offered and approved",
    }
}

fn offer_status_look(readings: &TailnetReadings) -> StatusLook {
    match readings.tailscale.get() {
        Some(Tailscale::Running(tailnet)) => StatusLook::from(tailnet.exit_offer),
        Some(Tailscale::Stopped | Tailscale::Starting) | None => StatusLook::default(),
    }
}

pub struct ExitOffer {
    pub state: IndicatorState,
}

impl ExitOffer {
    pub const NAME: &str = "Offer as exit node";

    pub fn presence(&self, readings: &TailnetReadings) -> Presence {
        running_presence(&readings.tailscale)
    }
}

impl PanelNode for ExitOffer {
    type Message = TailnetRowMessage;
    type Input<'input> = PlacedReading<'input, TailnetReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, TailnetReadings>,
    ) -> NodeGestures<'node, TailnetRowMessage> {
        let readings = input.reading;
        let Some(Tailscale::Running(tailnet)) = readings.tailscale.get() else {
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
        input: PlacedReading<'node, TailnetReadings>,
    ) -> Element<'node, TailnetRowMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node TailnetReadings,
            gestures: &NodeGestures<'node, TailnetRowMessage>,
        ) -> Element<'node, TailnetRowMessage> {
            NodeValue::from(&readings.tailscale).view(config, |tailscale| match tailscale {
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
            readings: &TailnetReadings,
        ) -> Element<'node, TailnetRowMessage> {
            status_glyph(
                Phosphor::Broadcast(Weight::Regular).into(),
                offer_status_look(readings),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, input);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, input.reading))
                        .value(value_view(config, input.reading, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                row![
                    icon_view(config, input.reading),
                    value_view(config, input.reading, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, &gestures),
        }
    }

    fn update(
        &mut self,
        message: TailnetRowMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<TailnetRowMessage> {
        match message {
            TailnetRowMessage::Press(_) => NodeAction::None,
            TailnetRowMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for ExitOffer {
    type CardInput<'input> = PlacedReading<'input, TailnetReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = 'sections: {
            let Some(Tailscale::Running(tailnet)) = readings.tailscale.get() else {
                break 'sections Vec::new();
            };
            let blocked_entry = match tailnet.offer_control() {
                ExitOfferControl::BlockedByExitNodeInUse => vec![
                    LabeledValue::new("Blocked", USE_BLOCKS_OFFERING_TEXT).level(Severity::Warning),
                ],
                ExitOfferControl::Switchable(_) => Vec::new(),
            };
            readings.tailscale.hover_card_with(vec![Section::new(
                "Status",
                dictionary_table(
                    [LabeledValue::new(
                        "Exit node",
                        exit_offer_text(tailnet.exit_offer),
                    )]
                    .into_iter()
                    .chain(blocked_entry),
                ),
            )])
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
