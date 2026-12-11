mod flags;

use std::future::ready;

use clap::{Args, ValueEnum};
use futures::{StreamExt, stream};
use sottomano_ctl::{
    notification_outcome_signals::NotificationOutcomesProxy,
    window_notifications::{NotifyRequest, ToastWindowTarget, WindowNotifierProxy},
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
                sections, severity, actions, focused_window and window."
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
    Closed { id: u32 },
}

impl NotificationOutcome {
    fn id(&self) -> u32 {
        match self {
            NotificationOutcome::Invoked { id, .. } | NotificationOutcome::Closed { id } => *id,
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
        let closed = outcomes.receive_notification_closed().await?.map(|signal| {
            NotificationOutcome::Closed {
                id: signal.args().unwrap().id,
            }
        });
        let notifier = WindowNotifierProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        let shown = match request.window {
            ToastWindowTarget::SenderWindow => notifier.notify(request.notification).await,
            ToastWindowTarget::TitledWindow(window) => {
                notifier
                    .notify_titled_window(request.notification, window)
                    .await
            }
        };
        let id = match panel_delivery(shown)? {
            PanelDelivery::Delivered(id) => id,
            PanelDelivery::PanelAbsent => return Ok(()),
        };
        if self.choice == ChoiceReporting::Ignore {
            return Ok(());
        }
        let outcome = stream::select(invoked, closed)
            .filter(|outcome| ready(outcome.id() == id))
            .next()
            .await;
        if let Some(NotificationOutcome::Invoked { action_key, .. }) = outcome {
            println!("{action_key}");
        }
        Ok(())
    }
}
