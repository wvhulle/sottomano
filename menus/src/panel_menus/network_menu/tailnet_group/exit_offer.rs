use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::network_connectivity::tailscale_status::{
    ExitNodeOffer, ExitOfferControl, ExitOfferSwitch, Tailnet,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{TailnetGroup, TailnetInteraction, TailnetMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Press, Refresh},
        toggle_control::SwitchPosition,
    },
    panel_menus::network_menu::tailnet_group::Tailscale,
};

const USE_BLOCKS_OFFERING_TEXT: &str = "stop using the exit node first";

pub(super) fn exit_offer_text(exit_offer: ExitNodeOffer) -> &'static str {
    match exit_offer {
        ExitNodeOffer::NotOffered => "not offered",
        ExitNodeOffer::AwaitingApproval => "offered, awaiting approval",
        ExitNodeOffer::Approved => "offered and approved",
    }
}

pub(super) struct ExitOfferIndicator<'view> {
    pub(super) tailnet: &'view Tailnet,
}

impl ExitOfferIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let blocked_entry = matches!(
            self.tailnet.offer_control(),
            ExitOfferControl::BlockedByExitNodeInUse
        )
        .then(|| LabeledValue::new("Blocked", USE_BLOCKS_OFFERING_TEXT).level(Severity::Warning));
        vec![Section::new(
            "Status",
            dictionary_table(
                [LabeledValue::new(
                    "Exit node",
                    exit_offer_text(self.tailnet.exit_offer),
                )]
                .into_iter()
                .chain(blocked_entry),
            ),
        )]
    }
}

pub struct ExitOffer<'model> {
    pub tailnet_group: &'model TailnetGroup,
}

impl<'model> PanelNode<'model> for ExitOffer<'model> {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Offer as exit node")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Broadcast(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(Tailscale::Running(tailnet)) = self.tailnet_group.tailscale.get() else {
            return Vec::new();
        };
        self.tailnet_group
            .tailscale
            .hover_card_with(ExitOfferIndicator { tailnet }.hover_card())
    }
}

impl<'model> Indicator<'model> for ExitOffer<'model> {
    type Reading = Tailscale;

    fn reading(&self) -> Held<'model, Tailscale> {
        Held::from(&self.tailnet_group.tailscale).unlisted_while_absent()
    }

    fn listed(&self, tailscale: &'model Tailscale) -> Presence {
        match tailscale {
            Tailscale::Running(_) => Presence::Listed,
            Tailscale::Stopped | Tailscale::Starting => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        tailscale: &'model Tailscale,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match tailscale {
            Tailscale::Running(tailnet) => IndicatorReadout {
                label: match tailnet.offer_control() {
                    ExitOfferControl::Switchable(_) => ReadoutLabel::Unlabeled,
                    ExitOfferControl::BlockedByExitNodeInUse => {
                        ReadoutLabel::Labeled("blocked".to_owned())
                    }
                },
                ..IndicatorReadout::default()
            },
            Tailscale::Stopped | Tailscale::Starting => IndicatorReadout::default(),
        }
    }

    fn alert(
        &self,
        tailscale: &'model Tailscale,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(
            "Offer as exit node",
            match tailscale {
                Tailscale::Running(tailnet) => StatusLook::from(tailnet.exit_offer),
                Tailscale::Stopped | Tailscale::Starting => StatusLook::default(),
            },
        )
    }

    fn pressed(
        &self,
        tailscale: &'model Tailscale,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, TailnetInteraction> {
        let (MouseGesture::LeftClick, Tailscale::Running(tailnet)) = (gesture, tailscale) else {
            return Press::Inert;
        };
        match tailnet.offer_control() {
            ExitOfferControl::Switchable(exit_offer_switch @ ExitOfferSwitch::StopOffering) => {
                Press::Switches {
                    position: SwitchPosition::On,
                    does: "stop offering this machine as an exit node",
                    interaction: TailnetInteraction::SwitchExitOffer(exit_offer_switch),
                }
            }
            ExitOfferControl::Switchable(exit_offer_switch @ ExitOfferSwitch::StartOffering) => {
                Press::Switches {
                    position: SwitchPosition::Off,
                    does: "offer this machine as an exit node",
                    interaction: TailnetInteraction::SwitchExitOffer(exit_offer_switch),
                }
            }
            ExitOfferControl::BlockedByExitNodeInUse => Press::Inert,
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<TailnetMessage, TailnetInteraction> {
        Refresh::Interaction(TailnetInteraction::Refresh)
    }
}
