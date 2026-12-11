mod flags;

use std::future::ready;

use clap::{Args, ValueEnum};
use futures::{StreamExt, stream};
use sottomano_ctl::{
    notification_outcome_signals::NotificationOutcomesProxy,
    window_notifications::{NotifyRequest, SenderBinding, ToastWindowTarget, WindowNotifierProxy},
};
use zbus::{Connection, proxy::CacheProperties};

use self::flags::NotifyFlags;
use crate::session_bus_reach::{PanelDelivery, panel_delivery};

#[derive(Debug, Args)]
pub struct NotifyArguments {
    #[arg(
        long,
        conflicts_with = "notify_flags",
        help = "The whole toast as JSON instead of flags: summary, program, and optionally \
                sections, severity, actions, focused_window, window, tag, progress and reply."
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

const UNKNOWN_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";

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
        let request = match self.json {
            Some(request) => request,
            None => NotifyRequest::from(self.flags),
        };
        let outcomes = NotificationOutcomesProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let invoked = outcomes.receive_action_invoked().await?.map(|signal| {
            let arguments = signal.args().unwrap();
            NotificationOutcome::Invoked {
                id: arguments.id,
                action_key: arguments.action_key,
            }
        });
        let replied = outcomes
            .receive_notification_replied()
            .await?
            .map(|signal| {
                let arguments = signal.args().unwrap();
                NotificationOutcome::Replied {
                    id: arguments.id,
                    reply_text: arguments.text,
                }
            });
        let closed = outcomes.receive_notification_closed().await?.map(|signal| {
            NotificationOutcome::Closed {
                id: signal.args().unwrap().id,
            }
        });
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
        let outcome = stream::select(stream::select(invoked, replied), closed)
            .filter(|outcome| ready(outcome.id() == id))
            .next()
            .await;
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
