use std::{io, process::ExitCode};

use clap::{Args, Subcommand};
use jiff::{SignedDuration, ToSpan, Zoned, civil::Time};
use sottomano_bus_contract::{
    bus_contract::{ControlCallRefusal, NOTIFICATION_QUIET_MODE_PATH},
    notification_quiet_mode::{
        NotificationQuietMode1Proxy, QuietControlSource, QuietState, UNBOUNDED_END,
    },
    session_bus_reach::panel_delivery,
};
use tokio::{process::Command, signal::ctrl_c};
use zbus::{Connection, proxy::CacheProperties};

use crate::commands::status_follow::{RenderedStatus, StatusFlags, StatusFormat, local_time};

#[derive(Debug, Args)]
pub struct QuietArguments {
    #[command(subcommand)]
    action: QuietAction,
}

#[derive(Debug, Subcommand)]
enum QuietAction {
    #[command(
        about = "Hold toasts back: until the next quiet hours edge, or for the span --for or \
                 --until gives."
    )]
    On(QuietSpan),
    #[command(
        about = "Let toasts through, pausing scheduled quiet hours: until the next edge, or for \
                 the span --for or --until gives."
    )]
    Off(QuietSpan),
    #[command(
        about = "Stay quiet while COMMAND runs, or until interrupted when no command is given. \
                 Quiet ends when the last hold ends."
    )]
    Hold {
        #[arg(
            trailing_var_arg = true,
            allow_hyphen_values = true,
            value_name = "COMMAND"
        )]
        command: Vec<String>,
    },
    #[command(about = "Drop manual quiet changes and holds, and follow the quiet hours schedule.")]
    Schedule,
    #[command(about = "Print whether toasts are held back, what decided it, and until when.")]
    Status(StatusFlags),
}

#[derive(Debug, Args)]
struct QuietSpan {
    #[arg(
        long = "for",
        value_name = "DURATION",
        conflicts_with = "until",
        help = "How long it lasts, such as 25m or 1h 30m."
    )]
    lasting: Option<SignedDuration>,
    #[arg(
        long,
        value_name = "TIME",
        help = "Local clock time it lasts until, such as 14:30; a time already past today means \
                tomorrow."
    )]
    until: Option<Time>,
}

enum RequestedEnd {
    NextScheduleEdge,
    UnixSeconds(i64),
}

#[derive(Debug, thiserror::Error)]
pub enum QuietFailure {
    #[error("session bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("panel refused: {0}")]
    Refused(#[from] ControlCallRefusal),
    #[error("time: {0}")]
    Time(#[from] jiff::Error),
    #[error("command: {0}")]
    Command(#[from] io::Error),
}

impl QuietSpan {
    fn requested_end(&self) -> Result<RequestedEnd, jiff::Error> {
        let now = Zoned::now();
        if let Some(lasting) = self.lasting {
            return Ok(RequestedEnd::UnixSeconds(
                now.checked_add(lasting)?.timestamp().as_second(),
            ));
        }
        let Some(until) = self.until else {
            return Ok(RequestedEnd::NextScheduleEdge);
        };
        let today_at = now.with().time(until).build()?;
        let ends_at = if today_at <= now {
            today_at.checked_add(1.day())?
        } else {
            today_at
        };
        Ok(RequestedEnd::UnixSeconds(ends_at.timestamp().as_second()))
    }
}

async fn set_quiet(
    quiet_mode: &NotificationQuietMode1Proxy<'_>,
    state: QuietState,
    span: &QuietSpan,
) -> Result<(), QuietFailure> {
    let requested = match span.requested_end()? {
        RequestedEnd::NextScheduleEdge => quiet_mode.set_until_schedule_edge(state).await,
        RequestedEnd::UnixSeconds(until) => quiet_mode.set_until(state, until).await,
    };
    panel_delivery(requested)?;
    Ok(())
}

async fn hold_quiet(
    quiet_mode: &NotificationQuietMode1Proxy<'_>,
    command: &[String],
) -> Result<ExitCode, QuietFailure> {
    if let Err(hold_failure) = panel_delivery(quiet_mode.hold().await) {
        eprintln!("sottomanoctl: quiet hold refused: {hold_failure}");
    }
    let Some((program, program_arguments)) = command.split_first() else {
        ctrl_c().await?;
        return Ok(ExitCode::SUCCESS);
    };
    let finished = Command::new(program)
        .args(program_arguments)
        .status()
        .await?;
    let Some(exit_code) = finished.code() else {
        return Ok(ExitCode::FAILURE);
    };
    match u8::try_from(exit_code) {
        Ok(narrow_exit_code) => Ok(ExitCode::from(narrow_exit_code)),
        Err(out_of_range) => {
            eprintln!("sottomanoctl: exit code {exit_code}: {out_of_range}");
            Ok(ExitCode::FAILURE)
        }
    }
}

struct PrintedStatus {
    state: QuietState,
    control: QuietControlSource,
    ends_at_unix_seconds: i64,
}

impl PrintedStatus {
    async fn read(quiet_mode: &NotificationQuietMode1Proxy<'_>) -> zbus::Result<Self> {
        Ok(Self {
            state: quiet_mode.quiet_state().await?,
            control: quiet_mode.control_source().await?,
            ends_at_unix_seconds: quiet_mode.ends_at_unix_seconds().await?,
        })
    }
}

impl RenderedStatus for PrintedStatus {
    fn rendered(&self, format: StatusFormat) -> String {
        let local_end = local_time(self.ends_at_unix_seconds, UNBOUNDED_END);
        if format == StatusFormat::Json {
            return serde_json::json!({
                "state": self.state.to_string(),
                "control": self.control.to_string(),
                "ends_at": local_end.map(|end| end.timestamp().to_string()),
            })
            .to_string();
        }
        match local_end {
            Some(end) => format!(
                "{} ({}) until {}",
                self.state,
                self.control,
                end.strftime("%a %H:%M")
            ),
            None => format!("{} ({})", self.state, self.control),
        }
    }
}

impl QuietArguments {
    pub async fn send(self, connection: &Connection) -> Result<ExitCode, QuietFailure> {
        let quiet_mode = NotificationQuietMode1Proxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        match self.action {
            QuietAction::On(span) => set_quiet(&quiet_mode, QuietState::Quiet, &span).await?,
            QuietAction::Off(span) => {
                set_quiet(&quiet_mode, QuietState::Audible, &span).await?;
            }
            QuietAction::Hold { command } => return hold_quiet(&quiet_mode, &command).await,
            QuietAction::Schedule => {
                panel_delivery(quiet_mode.follow_schedule().await)?;
            }
            QuietAction::Status(status_flags) => {
                let destination = quiet_mode.inner().destination().to_owned();
                status_flags
                    .print(
                        connection,
                        destination,
                        NOTIFICATION_QUIET_MODE_PATH,
                        || PrintedStatus::read(&quiet_mode),
                    )
                    .await?;
            }
        }
        Ok(ExitCode::SUCCESS)
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;
    use jiff::{SignedDuration, civil::Time};

    use super::QuietSpan;

    #[derive(Debug, Parser)]
    struct SpanCommandLine {
        #[command(flatten)]
        span: QuietSpan,
    }

    #[test]
    fn a_clock_time_and_a_duration_parse_as_quiet_spans() {
        let until_span = SpanCommandLine::parse_from(["quiet", "--until", "14:30"]).span;
        assert_eq!(until_span.until, Some(Time::constant(14, 30, 0, 0)));
        let lasting_span = SpanCommandLine::parse_from(["quiet", "--for", "1h 30m"]).span;
        assert_eq!(lasting_span.lasting, Some(SignedDuration::from_mins(90)));
    }

    #[test]
    fn a_span_takes_either_a_duration_or_a_clock_time() {
        let both = SpanCommandLine::try_parse_from(["quiet", "--for", "5m", "--until", "14:30"]);
        assert!(both.is_err());
    }
}
