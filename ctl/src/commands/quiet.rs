use std::{io, process::ExitCode};

use clap::{Args, Subcommand};
use futures::StreamExt;
use jiff::{SignedDuration, Timestamp, ToSpan, Zoned, civil::Time, tz::TimeZone};
use sottomano_ctl::{
    bus_contract::QUIET_OBJECT_PATH,
    quiet_control::{QuietControlProxy, QuietState},
};
use tokio::{process::Command, signal::ctrl_c};
use zbus::{Connection, fdo::PropertiesProxy, proxy::CacheProperties};

use crate::session_bus_reach::panel_delivery;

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
    Status {
        #[arg(long, help = "Keep printing the status each time it changes.")]
        follow: bool,
        #[arg(long, help = "Print each status as a JSON object.")]
        json: bool,
    },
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
    quiet_control: &QuietControlProxy<'_>,
    state: QuietState,
    span: &QuietSpan,
) -> Result<(), QuietFailure> {
    let requested = match span.requested_end()? {
        RequestedEnd::NextScheduleEdge => quiet_control.set_until_schedule_edge(state).await,
        RequestedEnd::UnixSeconds(until) => quiet_control.set_until(state, until).await,
    };
    panel_delivery(requested)?;
    Ok(())
}

async fn hold_quiet(
    quiet_control: &QuietControlProxy<'_>,
    command: &[String],
) -> Result<ExitCode, QuietFailure> {
    if let Err(hold_failure) = panel_delivery(quiet_control.hold().await) {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusUpdates {
    Once,
    Follow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusFormat {
    Text,
    Json,
}

struct PrintedStatus {
    state: String,
    control: String,
    ends_at: String,
}

impl PrintedStatus {
    async fn read(quiet_control: &QuietControlProxy<'_>) -> zbus::Result<Self> {
        Ok(Self {
            state: quiet_control.state().await?,
            control: quiet_control.control().await?,
            ends_at: quiet_control.ends_at().await?,
        })
    }

    fn local_end(&self) -> Option<Zoned> {
        if self.ends_at.is_empty() {
            return None;
        }
        match self.ends_at.parse::<Timestamp>() {
            Ok(ends_at) => Some(ends_at.to_zoned(TimeZone::system())),
            Err(unreadable_end) => {
                eprintln!("sottomanoctl: quiet end {}: {unreadable_end}", self.ends_at);
                None
            }
        }
    }

    fn rendered(&self, format: StatusFormat) -> String {
        if format == StatusFormat::Json {
            let ends_at = self.local_end().map(|end| end.timestamp().to_string());
            return serde_json::json!({
                "state": self.state,
                "control": self.control,
                "ends_at": ends_at,
            })
            .to_string();
        }
        match self.local_end() {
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

async fn print_status(
    connection: &Connection,
    quiet_control: &QuietControlProxy<'_>,
    updates: StatusUpdates,
    format: StatusFormat,
) -> Result<(), QuietFailure> {
    let mut last_printed = PrintedStatus::read(quiet_control).await?.rendered(format);
    println!("{last_printed}");
    if updates == StatusUpdates::Once {
        return Ok(());
    }
    let properties = PropertiesProxy::builder(connection)
        .destination(quiet_control.inner().destination().to_owned())?
        .path(QUIET_OBJECT_PATH)?
        .build()
        .await?;
    let mut changes = properties.receive_properties_changed().await?;
    while changes.next().await.is_some() {
        let current = PrintedStatus::read(quiet_control).await?.rendered(format);
        if current != last_printed {
            println!("{current}");
            last_printed = current;
        }
    }
    Ok(())
}

impl QuietArguments {
    pub async fn send(self, connection: &Connection) -> Result<ExitCode, QuietFailure> {
        let quiet_control = QuietControlProxy::builder(connection)
            .cache_properties(CacheProperties::No)
            .build()
            .await?;
        match self.action {
            QuietAction::On(span) => set_quiet(&quiet_control, QuietState::Quiet, &span).await?,
            QuietAction::Off(span) => {
                set_quiet(&quiet_control, QuietState::Audible, &span).await?;
            }
            QuietAction::Hold { command } => return hold_quiet(&quiet_control, &command).await,
            QuietAction::Schedule => {
                panel_delivery(quiet_control.follow_schedule().await)?;
            }
            QuietAction::Status { follow, json } => {
                let updates = if follow {
                    StatusUpdates::Follow
                } else {
                    StatusUpdates::Once
                };
                let format = if json {
                    StatusFormat::Json
                } else {
                    StatusFormat::Text
                };
                print_status(connection, &quiet_control, updates, format).await?;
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
