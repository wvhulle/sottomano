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
use sottomano_system_readings::network_connectivity::{
    modem_manager_mobile::{Mobile, MobileModems, ModemFailure, ModemState},
    network_manager_proxies::{LinkPhase, RadioPower},
};
use sottomano_toml_config::Config;

use super::{MobileModemsGroup, MobileModemsInteraction, MobileModemsMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::NodeIcon,
    panel_node::{Held, Indicator, PanelNode, Presence, Press},
};

pub struct ModemConnectionSwitch<'view> {
    pub modem: &'view Mobile,
}

impl ModemConnectionSwitch<'_> {
    #[must_use]
    pub fn press_does(&self) -> &'static str {
        if self.modem.link_state() == LinkPhase::Up {
            "disconnect this modem"
        } else {
            "connect this modem"
        }
    }

    pub fn hover_card(&self) -> Vec<Section> {
        let mut status_entries = Vec::new();
        if self.modem.state != ModemState::Unreported {
            status_entries.push(LabeledValue::new(
                "Connection State",
                self.modem.state.label(),
            ));
        }
        if let ModemState::Failed { reason } = self.modem.state
            && reason != ModemFailure::Unspecified
        {
            status_entries.push(LabeledValue::new("Failure Reason", reason.label()));
        }
        vec![Section::new("Status", dictionary_table(status_entries))]
    }
}

impl MobileModemsGroup {
    pub(super) fn modem_connection_hover_card(&self, modem: &Mobile) -> Vec<Section> {
        self.mobile_modems
            .hover_card_with(ModemConnectionSwitch { modem }.hover_card())
    }
}

pub struct ModemConnection<'model> {
    pub mobile_modems: &'model MobileModemsGroup,
    pub modem: &'model Mobile,
}

impl<'model> PanelNode<'model> for ModemConnection<'model> {
    type Message = MobileModemsMessage;
    type Interaction = MobileModemsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Connection")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(if self.modem.link_state() == LinkPhase::Up {
            Phosphor::ToggleRight(Weight::Regular).into()
        } else {
            Phosphor::ToggleLeft(Weight::Regular).into()
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.mobile_modems.modem_connection_hover_card(self.modem)
    }
}

impl<'model> Indicator<'model> for ModemConnection<'model> {
    type Reading = MobileModems;

    fn reading(&self) -> Held<'model, MobileModems> {
        Held::from(&self.mobile_modems.mobile_modems)
    }

    fn listed(&self, _modems: &'model MobileModems) -> Presence {
        if self.modem.radio_power() == RadioPower::On {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }

    fn alert(
        &self,
        _modems: &'model MobileModems,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new("Connection", StatusLook::from(self.modem.link_state()))
    }

    fn pressed(
        &self,
        _modems: &'model MobileModems,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Self::Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.modem.link_state().into(),
                does: ModemConnectionSwitch { modem: self.modem }.press_does(),
                interaction: MobileModemsInteraction::ToggleModem(self.modem.modem_path.clone()),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
