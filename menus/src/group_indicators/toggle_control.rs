use std::borrow::Cow;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, hover_card_body::Section},
    indicator_group_identity::NodeName,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    network_connectivity::{
        network_manager_proxies::{LinkPhase, RadioPower},
        tailscale_exit_nodes::ExitNodeLanAccess,
        tailscale_status::ExitNodeUse,
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{Held, Indicator, PanelNode, Press},
        subscribed_snapshot::{CommandOutcome, SubscribedSnapshot},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchPosition {
    On,
    Off,
}

impl From<SwitchPosition> for StatusLook {
    fn from(switch_position: SwitchPosition) -> Self {
        match switch_position {
            SwitchPosition::On => StatusLook::default(),
            SwitchPosition::Off => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }
}

impl From<LinkPhase> for SwitchPosition {
    fn from(link_state: LinkPhase) -> Self {
        match link_state {
            LinkPhase::Up => SwitchPosition::On,
            LinkPhase::Switching | LinkPhase::Down => SwitchPosition::Off,
        }
    }
}

impl From<RadioPower> for SwitchPosition {
    fn from(radio_power: RadioPower) -> Self {
        match radio_power {
            RadioPower::On => SwitchPosition::On,
            RadioPower::Off => SwitchPosition::Off,
        }
    }
}

impl From<ExitNodeUse> for SwitchPosition {
    fn from(node_use: ExitNodeUse) -> Self {
        match node_use {
            ExitNodeUse::InUse => SwitchPosition::On,
            ExitNodeUse::Unused => SwitchPosition::Off,
        }
    }
}

impl From<ExitNodeLanAccess> for SwitchPosition {
    fn from(lan_access: ExitNodeLanAccess) -> Self {
        match lan_access {
            ExitNodeLanAccess::Allowed => SwitchPosition::On,
            ExitNodeLanAccess::Blocked => SwitchPosition::Off,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SwitchPresses {
    pub turning_on: &'static str,
    pub turning_off: &'static str,
}

#[derive(Clone)]
pub struct IconToggle {
    pub name: Cow<'static, str>,
    pub icon: Phosphor,
    pub switch_position: SwitchPosition,
    pub presses: SwitchPresses,
}

impl IconToggle {
    #[must_use]
    pub fn new(
        name: impl Into<Cow<'static, str>>,
        icon: Phosphor,
        switch_position: impl Into<SwitchPosition>,
        presses: SwitchPresses,
    ) -> Self {
        Self {
            name: name.into(),
            icon,
            switch_position: switch_position.into(),
            presses,
        }
    }

    #[must_use]
    pub fn press_does(&self) -> &'static str {
        match self.switch_position {
            SwitchPosition::On => self.presses.turning_off,
            SwitchPosition::Off => self.presses.turning_on,
        }
    }
}

pub trait ToggleableSource: SnapshotSource {
    #[must_use]
    fn toggled_value(&self) -> Self;
    fn apply_toggle(&self) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static;
    fn press_action_text(&self) -> &'static str;
    fn switch_position(&self) -> SwitchPosition;
}

pub struct ToggleControl<S: ToggleableSource> {
    pub sample: SubscribedSnapshot<S>,
}

impl<S: ToggleableSource> Default for ToggleControl<S> {
    fn default() -> Self {
        Self {
            sample: SubscribedSnapshot::default(),
        }
    }
}

#[derive(Debug)]
pub enum ToggleMessage<S: ToggleableSource> {
    Sample(SnapshotDelivery<S>),
    Applied,
    Refused(S::Error),
}

impl<S: ToggleableSource> ToggleControl<S> {
    pub fn subscription(inputs: S::StreamInputs) -> Subscription<ToggleMessage<S>> {
        snapshot_subscription::<S>(inputs).map(ToggleMessage::Sample)
    }

    pub fn refresh(inputs: S::StreamInputs) -> Task<ToggleMessage<S>> {
        first_delivery::<S>(inputs).map(ToggleMessage::Sample)
    }

    pub fn update(&mut self, message: ToggleMessage<S>, clock: Clock) -> Task<ToggleMessage<S>> {
        match message {
            ToggleMessage::Sample(sample) => {
                self.sample.receive(sample, clock);
                Task::none()
            }
            ToggleMessage::Applied => Task::none(),
            ToggleMessage::Refused(refusal) => {
                self.sample
                    .apply_command(CommandOutcome::Refused { refusal });
                Task::none()
            }
        }
    }

    pub fn press(&mut self) -> Task<ToggleMessage<S>> {
        let Some(current) = self.sample.get().cloned() else {
            return Task::none();
        };
        self.sample.apply_command(CommandOutcome::Applied {
            expected_snapshot: current.toggled_value(),
        });
        Task::future(current.apply_toggle()).map(|applied| match applied {
            Ok(()) => ToggleMessage::Applied,
            Err(refusal) => ToggleMessage::Refused(refusal),
        })
    }

    pub fn apply_command(&mut self, command_outcome: CommandOutcome<S>) {
        self.sample.apply_command(command_outcome);
    }

    pub fn hover_card(&self) -> Vec<Section> {
        self.sample.hover_card_with(Vec::new())
    }
}

pub struct ToggleIndicator<Interaction> {
    pub toggle: IconToggle,
    pub interaction: Interaction,
    pub card: Vec<Section>,
}

impl<'model, Interaction: Into<IndicatorGroupInteraction> + Clone + 'model> PanelNode<'model>
    for ToggleIndicator<Interaction>
{
    type Message = PanelMenusMessage;
    type Interaction = Interaction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.toggle.name.clone())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.toggle.icon.with_weight(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook::from(self.toggle.switch_position)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.card.clone()
    }
}

impl<'model, Interaction: Into<IndicatorGroupInteraction> + Clone + 'model> Indicator<'model>
    for ToggleIndicator<Interaction>
{
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, Interaction> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.toggle.switch_position,
                does: self.toggle.press_does(),
                interaction: self.interaction.clone(),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
