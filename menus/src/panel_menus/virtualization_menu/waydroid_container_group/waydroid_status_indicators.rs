use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    waydroid_container::{
        SessionLcdDensity, SessionUserName, WaydroidListing, WaydroidReadout, WaydroidState,
    },
};
use sottomano_toml_config::Config;

use super::WAYDROID_CONTAINER_UNIT;
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode},
        process_usage_cells::approximate_memory_text,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Clone, Copy)]
pub(super) enum ShownWaydroid<'view> {
    Detailed(&'view WaydroidReadout),
    Listed(&'view WaydroidListing),
}

impl<'view> ShownWaydroid<'view> {
    pub(super) fn state(self) -> &'view WaydroidState {
        match self {
            ShownWaydroid::Detailed(readout) => &readout.state,
            ShownWaydroid::Listed(listing) => &listing.state,
        }
    }

    pub(super) fn container(self) -> ContainerRunState {
        self.state().container_run_state()
    }
}

pub(super) struct WaydroidContainerIndicator<'view> {
    pub(super) shown: ShownWaydroid<'view>,
}

impl WaydroidContainerIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let mut detail_entries = vec![
            LabeledValue::new("State", self.shown.container().label()),
            LabeledValue::new("Unit", WAYDROID_CONTAINER_UNIT),
        ];
        if let ShownWaydroid::Detailed(WaydroidReadout {
            memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
            ..
        }) = self.shown
        {
            detail_entries.push(LabeledValue::new(
                "Memory use",
                approximate_memory_text(*memory_in_use),
            ));
        }
        vec![Section::new("Status", dictionary_table(detail_entries))]
    }
}

pub(super) struct WaydroidSessionIndicator<'view> {
    pub(super) state: &'view WaydroidState,
}

impl WaydroidSessionIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let WaydroidState::Session {
            session_state,
            user_name,
            lcd_density,
        } = self.state
        else {
            return vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new("Session", "none")]),
            )];
        };
        let mut detail_entries = vec![LabeledValue::new("Session", session_state.clone())];
        if let SessionUserName::Reported(user_name) = user_name {
            detail_entries.push(LabeledValue::new("User", user_name.clone()));
        }
        if let SessionLcdDensity::Reported(lcd_density) = lcd_density {
            detail_entries.push(LabeledValue::new("Screen density", lcd_density.clone()));
        }
        vec![Section::new("Status", dictionary_table(detail_entries))]
    }
}

impl<'model> PanelNode<'model> for WaydroidContainerIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Container"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::Package(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let status_look: StatusLook = self.shown.container().into();
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for WaydroidContainerIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label = match self.shown {
            ShownWaydroid::Detailed(WaydroidReadout {
                memory_in_use: ContainerMemoryUse::Measured(memory_in_use),
                ..
            }) if self.shown.container() == ContainerRunState::Running => {
                approximate_memory_text(*memory_in_use)
            }
            ShownWaydroid::Detailed(_) | ShownWaydroid::Listed(_) => {
                self.shown.container().label().to_owned()
            }
        };
        IndicatorReadout {
            label: ReadoutLabel::Labeled(label),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}

impl<'model> PanelNode<'model> for WaydroidSessionIndicator<'model> {
    type Message = PanelMenusMessage;
    type Interaction = IndicatorGroupInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(Cow::from("Session"))
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let glyph: IconGlyph = Phosphor::DeviceMobile(Weight::Regular).into();
        NodeIcon::Glyph(glyph)
    }

    fn status(&self) -> StatusLook {
        let state = match self.state {
            WaydroidState::Session { .. } => StatusLook::default(),
            WaydroidState::ContainerOnly | WaydroidState::Absent => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        };
        let status_look: StatusLook = state;
        status_look
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for WaydroidSessionIndicator<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let label = match self.state {
            WaydroidState::Session { session_state, .. } => session_state.to_lowercase(),
            WaydroidState::ContainerOnly | WaydroidState::Absent => "no session".to_owned(),
        };
        IndicatorReadout {
            label: ReadoutLabel::Labeled(label),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }
}
