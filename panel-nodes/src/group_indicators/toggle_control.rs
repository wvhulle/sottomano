use std::{borrow::Cow, sync::Arc};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::background_work::{
        first_pushed_value, first_read_once_value, pushed_subscription, read_once_subscription,
    },
    glyph_icons::phosphor::Phosphor,
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        latest_source_value::{CommandOutcome, LatestSourceValue},
        value_cells::LabeledValue,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    PushedSource, ReadOnceSource, Source,
    home_assistant_entities::entity_controls::EntityPower,
    network_connectivity::{
        network_manager_proxies::{LinkPhase, RadioPower},
        tailscale_exit_nodes::ExitNodeLanAccess,
        tailscale_status::ExitNodeUse,
    },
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

impl From<EntityPower> for SwitchPosition {
    fn from(power: EntityPower) -> Self {
        match power {
            EntityPower::On => SwitchPosition::On,
            EntityPower::Off => SwitchPosition::Off,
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

pub trait ToggleableSource: Source {
    type ToggleInputs;

    #[must_use]
    fn toggled_value(&self) -> Self;
    fn apply_toggle(
        &self,
        toggle_inputs: Self::ToggleInputs,
    ) -> impl Future<Output = Result<(), Self::SourceError>> + Send + 'static;
    fn press_action_text(&self) -> &'static str;
    fn switch_position(&self) -> SwitchPosition;
}

pub struct ToggleControl<S: ToggleableSource> {
    pub sample: LatestSourceValue<S>,
}

impl<S: ToggleableSource> Default for ToggleControl<S> {
    fn default() -> Self {
        Self {
            sample: LatestSourceValue::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ToggleMessage<S: ToggleableSource> {
    Sample(Result<Arc<S>, <S as Source>::SourceError>),
    Applied,
    Refused(S::SourceError),
}

impl<S: ToggleableSource + PushedSource> ToggleControl<S> {
    pub fn pushed_subscription(inputs: S::SourceInputs) -> Subscription<ToggleMessage<S>> {
        pushed_subscription::<S>(inputs).map(ToggleMessage::Sample)
    }

    pub fn refresh_pushed(inputs: S::SourceInputs) -> Task<ToggleMessage<S>> {
        first_pushed_value::<S>(inputs).map(ToggleMessage::Sample)
    }

    pub fn update_pushed(&mut self, message: ToggleMessage<S>) -> Task<ToggleMessage<S>> {
        match message {
            ToggleMessage::Sample(sample) => {
                self.sample.receive_pushed(sample);
                Task::none()
            }
            command_message @ (ToggleMessage::Applied | ToggleMessage::Refused(_)) => {
                self.command_answered(command_message)
            }
        }
    }
}

impl<S: ToggleableSource + ReadOnceSource> ToggleControl<S> {
    pub fn read_once_subscription(inputs: S::SourceInputs) -> Subscription<ToggleMessage<S>> {
        read_once_subscription::<S>(inputs).map(ToggleMessage::Sample)
    }

    pub fn refresh_read_once(inputs: S::SourceInputs) -> Task<ToggleMessage<S>> {
        first_read_once_value::<S>(inputs).map(ToggleMessage::Sample)
    }

    pub fn update_read_once(&mut self, message: ToggleMessage<S>) -> Task<ToggleMessage<S>> {
        match message {
            ToggleMessage::Sample(sample) => {
                self.sample.receive_read_once(sample);
                Task::none()
            }
            command_message @ (ToggleMessage::Applied | ToggleMessage::Refused(_)) => {
                self.command_answered(command_message)
            }
        }
    }
}

impl<S: ToggleableSource> ToggleControl<S> {
    fn command_answered(&mut self, message: ToggleMessage<S>) -> Task<ToggleMessage<S>> {
        if let ToggleMessage::Refused(refusal) = message {
            self.sample
                .apply_command(CommandOutcome::Refused { refusal });
        }
        Task::none()
    }

    pub fn press(&mut self, toggle_inputs: S::ToggleInputs) -> Task<ToggleMessage<S>> {
        let Some(current) = self.sample.get() else {
            return Task::none();
        };
        let expected_value = Arc::new(current.toggled_value());
        let toggle_applied = current.apply_toggle(toggle_inputs);
        self.sample
            .apply_command(CommandOutcome::Applied { expected_value });
        Task::future(toggle_applied).map(|applied| match applied {
            Ok(()) => ToggleMessage::Applied,
            Err(refusal) => ToggleMessage::Refused(refusal),
        })
    }

    pub fn apply_command(&mut self, command_outcome: CommandOutcome<S>) {
        self.sample.apply_command(command_outcome);
    }
}

impl<S: ToggleableSource> From<&ToggleControl<S>> for Section {
    fn from(toggle_control: &ToggleControl<S>) -> Self {
        toggle_control.sample.section(|sample| {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "Switch",
                match sample.switch_position() {
                    SwitchPosition::On => "on",
                    SwitchPosition::Off => "off",
                },
            )]))
        })
    }
}
