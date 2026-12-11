mod flags;

use std::{future::ready, pin::pin};

use clap::{Args, ValueEnum};
use futures::TryStreamExt;
use sottomano_ctl::{
    notification_outcome_signals::{ActionInvoked, NotificationClosed, NotificationReplied},
    window_notifications::{NotifyRequest, SenderBinding, ToastWindowTarget, WindowNotifierProxy},
};
use zbus::{
    Connection, MatchRule, Message, MessageStream, message::Type as MessageKind,
    proxy::CacheProperties,
};

use self::flags::NotifyFlags;
use crate::session_bus_reach::{PanelDelivery, panel_delivery};

#[derive(Debug, Args)]
pub struct NotifyArguments {
    #[arg(
        long,
        conflicts_with = "notify_flags",
        help = "The whole toast as JSON instead of flags: summary, program, and optionally \
                body, format, severity, actions, focused_window, window, tag, progress and reply."
    )]
    json: Option<NotifyRequest>,
    #[command(flatten)]
    flags: NotifyFlags,
    #[arg(
        long,
        value_enum,
        default_value_t = ChoiceReporting::Ignore,
        help = "Print the key of the action the user picks; nothing is printed when the toast is dismissed."
    )]
    choice: ChoiceReporting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum ChoiceReporting {
    Ignore,
    Print,
}

#[derive(Debug, thiserror::Error)]
pub enum NotifyFailure {
    #[error("session bus: {0}")]
    Bus(#[from] zbus::Error),
}

enum NotificationOutcome {
    Invoked { id: u32, action_key: String },
    Replied { id: u32, reply_text: String },
    Closed { id: u32 },
}

impl NotificationOutcome {
    fn id(&self) -> u32 {
        match self {
            NotificationOutcome::Invoked { id, .. }
            | NotificationOutcome::Replied { id, .. }
            | NotificationOutcome::Closed { id } => *id,
        }
    }
}

enum OutcomeSignalFailure {
    Unrelated,
    Unreadable(zbus::Error),
}

impl TryFrom<Message> for NotificationOutcome {
    type Error = OutcomeSignalFailure;

    fn try_from(message: Message) -> Result<Self, Self::Error> {
        if let Some(invoked) = ActionInvoked::from_message(message.clone()) {
            let arguments = invoked.args().map_err(OutcomeSignalFailure::Unreadable)?;
            return Ok(NotificationOutcome::Invoked {
                id: arguments.id,
                action_key: arguments.action_key,
            });
        }
        if let Some(replied) = NotificationReplied::from_message(message.clone()) {
            let arguments = replied.args().map_err(OutcomeSignalFailure::Unreadable)?;
            return Ok(NotificationOutcome::Replied {
                id: arguments.id,
                reply_text: arguments.text,
            });
        }
        let closed =
            NotificationClosed::from_message(message).ok_or(OutcomeSignalFailure::Unrelated)?;
        let arguments = closed.args().map_err(OutcomeSignalFailure::Unreadable)?;
        Ok(NotificationOutcome::Closed { id: arguments.id })
    }
}

const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";
const NOTIFICATIONS_SERVICE: &str = "org.freedesktop.Notifications";
const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

async fn ordered_notification_outcomes(connection: &Connection) -> zbus::Result<MessageStream> {
    let outcome_signals = MatchRule::builder()
        .msg_type(MessageKind::Signal)
        .sender(NOTIFICATIONS_SERVICE)?
        .path(NOTIFICATIONS_PATH)?
        .interface(NOTIFICATIONS_SERVICE)?
        .build()
        .into_owned();
    MessageStream::for_match_rule(outcome_signals, connection, None).await
}

async fn show_request(
    notifier: &WindowNotifierProxy<'_>,
    request: NotifyRequest,
    sender_binding: SenderBinding,
) -> zbus::Result<u32> {
    let hinted = notifier
        .notify_with_hints(
            request.notification.clone(),
            request.bus_hints(sender_binding),
        )
        .await;
    match hinted {
        Err(zbus::Error::MethodError(error_name, _, _))
            if error_name.as_str() == UNKNOWN_METHOD =>
        {
            show_without_hints(notifier, request).await
        }
        hinted => hinted,
    }
}

async fn show_without_hints(
    notifier: &WindowNotifierProxy<'_>,
    request: NotifyRequest,
) -> zbus::Result<u32> {
    match request.window {
        ToastWindowTarget::SenderWindow => notifier.notify(request.notification).await,
        ToastWindowTarget::TitledWindow(window) => {
            notifier
                .notify_titled_window(request.notification, window)
                .await
        }
    }
}

impl NotifyArguments {
    pub async fn send(self, connection: &Connection) -> Result<(), NotifyFailure> {
        let mut request = match self.json {
            Some(request) => request,
            None => NotifyRequest::from(self.flags),
        };
        request.notification.body = request.format.markup(&request.notification.body);
        let outcome_signals = ordered_notification_outcomes(connection).await?;
        let notifier = WindowNotifierProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let sender_binding = match self.choice {
            ChoiceReporting::Print => SenderBinding::ClosesWithSender,
            ChoiceReporting::Ignore => SenderBinding::Independent,
        };
        let shown = show_request(&notifier, request, sender_binding).await;
        let id = match panel_delivery(shown)? {
            PanelDelivery::Delivered(id) => id,
            PanelDelivery::PanelAbsent => return Ok(()),
        };
        if self.choice == ChoiceReporting::Ignore {
            return Ok(());
        }
        let own_outcomes = outcome_signals
            .try_filter_map(|message| {
                ready(match NotificationOutcome::try_from(message) {
                    Ok(outcome) => Ok(Some(outcome)),
                    Err(OutcomeSignalFailure::Unrelated) => Ok(None),
                    Err(OutcomeSignalFailure::Unreadable(read_failure)) => Err(read_failure),
                })
            })
            .try_filter(|outcome| ready(outcome.id() == id));
        let outcome = pin!(own_outcomes).try_next().await?;
        match outcome {
            Some(NotificationOutcome::Invoked { action_key, .. }) => println!("{action_key}"),
            Some(NotificationOutcome::Replied { reply_text, .. }) => {
                println!("reply\n{reply_text}");
            }
            Some(NotificationOutcome::Closed { .. }) | None => {}
        }
        Ok(())
    }
}
