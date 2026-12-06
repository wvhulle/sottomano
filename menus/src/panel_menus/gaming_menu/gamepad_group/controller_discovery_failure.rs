use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::delivery_cadence_drivers::ChangeWatchFailure;
use sottomano_toml_config::{Config, severity::Severity};

use super::GamepadGroup;
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode},
    },
    panel_menus::gaming_menu::gamepad_group::{GamepadInteraction, GamepadMessage},
};

pub(super) const CONTROLLER_DISCOVERY_GROUP: &str = "controller_discovery";

#[derive(Debug, Default)]
pub(super) enum ControllerDiscovery {
    #[default]
    Watching,
    Failed(ChangeWatchFailure),
}

pub struct ControllerDiscoveryFailure<'failure> {
    discovery_failure: &'failure ChangeWatchFailure,
}

impl ControllerDiscoveryFailure<'_> {
    fn hover_card(&self) -> Vec<Section> {
        vec![
            Section::new(
                "Error",
                SectionWidget::paragraph(self.discovery_failure.to_string()),
            ),
            Section::new(
                "Hotplug",
                SectionWidget::paragraph(
                    "New or removed controllers are not noticed until the panel restarts.",
                ),
            ),
        ]
    }
}

impl GamepadGroup {}

impl<'model> PanelNode<'model> for ControllerDiscoveryFailure<'model> {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Controller discovery")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::GameController(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            activity: Activity::Off,
            severity: Severity::Critical,
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for ControllerDiscoveryFailure<'model> {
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
        IndicatorReadout {
            label: ReadoutLabel::Labeled("failed".to_owned()),
            ..IndicatorReadout::default()
        }
    }
}

#[derive(Clone, Copy)]
pub struct ControllerDiscoveryGroup<'model> {
    pub failure: &'model ChangeWatchFailure,
}

impl<'model> PanelNode<'model> for ControllerDiscoveryGroup<'model> {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("Controller discovery")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Joystick(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![self.headline().into()]
    }
}

impl<'model> IndicatorGroup<'model> for ControllerDiscoveryGroup<'model> {
    type Headline = ErasedIndicator<ControllerDiscoveryFailure<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(IndicatorGroupFamily::Gamepad, CONTROLLER_DISCOVERY_GROUP)
    }

    fn headline(&self) -> ErasedIndicator<ControllerDiscoveryFailure<'model>> {
        ErasedIndicator(ControllerDiscoveryFailure {
            discovery_failure: self.failure,
        })
    }
}
