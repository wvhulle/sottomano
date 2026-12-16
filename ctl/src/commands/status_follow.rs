use clap::Args;
use futures::StreamExt;
use jiff::{Timestamp, Zoned, tz::TimeZone};
use zbus::{Connection, fdo::PropertiesProxy, names::BusName};

#[derive(Debug, Args)]
pub struct StatusFlags {
    #[arg(long, help = "Keep printing the status each time it changes.")]
    follow: bool,
    #[arg(long, help = "Print each status as a JSON object.")]
    json: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFormat {
    Text,
    Json,
}

pub trait RenderedStatus {
    fn rendered(&self, format: StatusFormat) -> String;
}

pub fn local_time(unix_seconds: i64, unset_marker: i64) -> Option<Zoned> {
    if unix_seconds == unset_marker {
        return None;
    }
    match Timestamp::from_second(unix_seconds) {
        Ok(timestamp) => Some(timestamp.to_zoned(TimeZone::system())),
        Err(unreadable_time) => {
            eprintln!("sottomanoctl: time {unix_seconds}: {unreadable_time}");
            None
        }
    }
}

impl StatusFlags {
    pub async fn print<Status, Reading>(
        &self,
        connection: &Connection,
        destination: BusName<'_>,
        object_path: &str,
        read_status: impl Fn() -> Reading,
    ) -> zbus::Result<()>
    where
        Status: RenderedStatus,
        Reading: Future<Output = zbus::Result<Status>>,
    {
        let format = if self.json {
            StatusFormat::Json
        } else {
            StatusFormat::Text
        };
        let mut last_printed = read_status().await?.rendered(format);
        println!("{last_printed}");
        if !self.follow {
            return Ok(());
        }
        let properties = PropertiesProxy::builder(connection)
            .destination(destination.to_owned())
            .path(object_path)
            .build()
            .await?;
        let mut changes = properties.receive_properties_changed().await?;
        while changes.next().await.is_some() {
            let current = read_status().await?.rendered(format);
            if current != last_printed {
                println!("{current}");
                last_printed = current;
            }
        }
        Ok(())
    }
}
