use crate::{
    node_paths::IndicatorPath, notification_toasts::ongoing_toast::ToastIndicatorControls,
};
pub mod toast_countdown;
pub mod toast_reveal;

use std::{convert::identity, time::SystemTime};

use iced::time::Duration;
use sottomano_system_readings::desktop_notifications::notification_data::{
    CloseReason, NotificationData,
};
use sottomano_toml_config::{Config, notification_toasts::ToastCardConfig};

use self::toast_countdown::Countdown;
use super::{
    toast_card::toast_card_icons::CardIcons, toast_chimes::Chime, toast_placement::ToastPlacement,
};
use crate::{
    glyph_icons::icon_glyph::IconGlyph,
    notification_toasts::{
        announced_change::ChangeToastRequest,
        ongoing_toast::{OngoingKey, OngoingToast, RoutedToastAction, routed_button_actions},
        toast_identity::ToastId,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitPace {
    Dismissed,
    Faded,
}

impl ExitPace {
    fn fade(self, card: &ToastCardConfig) -> Duration {
        match self {
            Self::Dismissed => card.dismiss_fade,
            Self::Faded => card.expire_fade,
        }
    }
}

impl From<CloseReason> for ExitPace {
    fn from(close_reason: CloseReason) -> Self {
        match close_reason {
            CloseReason::Dismissed => Self::Dismissed,
            CloseReason::Expired | CloseReason::ClosedByCall | CloseReason::Undefined => {
                Self::Faded
            }
        }
    }
}

pub enum BodyClick<Routed> {
    Shell(Box<Routed>),
    DbusDefaultAction,
}

pub enum EventSource {
    DbusClient,
    ShellFailure,
    FinishedCommand,
    ChangeAnnouncement {
        indicator: IndicatorPath,
        glyph: IconGlyph,
    },
    ShellNotice {
        glyph: IconGlyph,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastPresence {
    Shown,
    Withdrawing { fade: Duration },
}

pub enum ToastKind {
    Event {
        at: SystemTime,
        source: EventSource,
    },
    Ongoing {
        key: OngoingKey,
        since: SystemTime,
        indicator_controls: ToastIndicatorControls,
    },
}

impl ToastKind {
    pub(super) fn glyph(&self) -> Option<IconGlyph> {
        match self {
            Self::Event {
                source:
                    EventSource::ChangeAnnouncement { glyph, .. } | EventSource::ShellNotice { glyph },
                ..
            } => Some(*glyph),
            Self::Event {
                source:
                    EventSource::DbusClient | EventSource::ShellFailure | EventSource::FinishedCommand,
                ..
            }
            | Self::Ongoing { .. } => None,
        }
    }
}

pub struct ToastContent<Routed> {
    pub id: ToastId,
    pub data: NotificationData,
    pub kind: ToastKind,
    pub body_click: BodyClick<Routed>,
    pub routed_actions: Vec<RoutedToastAction<Routed>>,
}

impl<Routed> ToastContent<Routed> {
    pub(super) fn shell_failure(
        id: ToastId,
        data: NotificationData,
        on_body_clicked: Routed,
        at: SystemTime,
    ) -> Self {
        Self {
            id,
            data,
            kind: ToastKind::Event {
                at,
                source: EventSource::ShellFailure,
            },
            body_click: BodyClick::Shell(Box::new(on_body_clicked)),
            routed_actions: Vec::new(),
        }
    }

    pub(super) fn finished_command(id: ToastId, data: NotificationData, at: SystemTime) -> Self {
        Self {
            id,
            data,
            kind: ToastKind::Event {
                at,
                source: EventSource::FinishedCommand,
            },
            body_click: BodyClick::DbusDefaultAction,
            routed_actions: Vec::new(),
        }
    }

    pub(super) fn change_announcement(
        sample: ChangeToastRequest<Routed>,
        level_change_timeout: Duration,
        at: SystemTime,
    ) -> Self {
        Self {
            id: ToastId::ChangeAnnouncement(sample.indicator.clone()),
            data: sample.toast_notification_data(level_change_timeout),
            kind: ToastKind::Event {
                at,
                source: EventSource::ChangeAnnouncement {
                    indicator: sample.indicator,
                    glyph: sample.glyph,
                },
            },
            body_click: BodyClick::Shell(Box::new(sample.on_body_clicked)),
            routed_actions: Vec::new(),
        }
    }

    pub(super) fn ongoing(toast: OngoingToast<Routed>) -> Self {
        Self {
            id: ToastId::Ongoing(toast.key.clone()),
            data: toast.toast_notification_data(),
            kind: ToastKind::Ongoing {
                key: toast.key,
                since: toast.since,
                indicator_controls: toast.indicator_controls,
            },
            body_click: BodyClick::Shell(Box::new(toast.on_body_clicked)),
            routed_actions: routed_button_actions(toast.action_buttons, identity),
        }
    }
}

pub(super) struct CardStart {
    pub(super) icons: CardIcons,
    pub(super) countdown: Countdown,
    pub(super) chime: Chime,
}

pub struct Notification<Routed> {
    pub id: ToastId,
    pub data: NotificationData,
    pub kind: ToastKind,
    pub body_click: BodyClick<Routed>,
    pub routed_actions: Vec<RoutedToastAction<Routed>>,
    pub icons: CardIcons,
    pub(super) place: ToastPlacement,
    pub(super) countdown: Countdown,
    pub(super) reply_draft: String,
    pub(super) chime: Chime,
    pub(super) presence: ToastPresence,
    pub(super) settling: CardSettling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CardSettling {
    Appearing,
    Settled,
}

impl<Routed> Notification<Routed> {
    pub(super) fn appearing(
        ToastContent {
            id,
            data,
            kind,
            body_click,
            routed_actions,
        }: ToastContent<Routed>,
        CardStart {
            icons,
            countdown,
            chime,
        }: CardStart,
        place: ToastPlacement,
    ) -> Self {
        Self {
            id,
            data,
            kind,
            body_click,
            routed_actions,
            icons,
            place,
            countdown,
            reply_draft: String::new(),
            chime,
            presence: ToastPresence::Shown,
            settling: CardSettling::Appearing,
        }
    }

    pub(super) fn replace_content(
        &mut self,
        ToastContent {
            data,
            kind,
            body_click,
            routed_actions,
            ..
        }: ToastContent<Routed>,
        icons: CardIcons,
        countdown: Countdown,
        place: ToastPlacement,
    ) {
        self.data = data;
        self.kind = kind;
        self.body_click = body_click;
        self.routed_actions = routed_actions;
        self.icons = icons;
        self.countdown = countdown;
        self.place = place;
    }

    pub(super) fn ongoing_key(&self) -> Option<&OngoingKey> {
        match &self.kind {
            ToastKind::Ongoing { key, .. } => Some(key),
            ToastKind::Event { .. } => None,
        }
    }

    pub(super) fn ongoing_since(&self) -> Option<SystemTime> {
        match &self.kind {
            ToastKind::Ongoing { since, .. } => Some(*since),
            ToastKind::Event { .. } => None,
        }
    }

    pub(super) fn withdraw(&mut self, pace: ExitPace, config: &Config) {
        self.countdown = Countdown::Unlimited;
        self.presence = ToastPresence::Withdrawing {
            fade: pace.fade(&config.notification_toasts.card),
        };
    }
}
