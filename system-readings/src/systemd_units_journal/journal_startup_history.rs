use std::{io, time::Duration};

use serde::Deserialize;
use serde_with::{DisplayFromStr, serde_as};
use systemd::{id128::Id128, journal::OpenOptions};

use crate::{
    system_protocol_clients::text_field_records::decode_text_fields,
    systemd_units_journal::{
        boot_timeline::{InitrdPhase, OsStartupPhases},
        journal_record_fields::MessageId,
    },
};

const SERVICE_MANAGER_PID: &str = "1";

#[serde_as]
#[derive(Debug, Deserialize)]
struct StartupFinishedRecord {
    #[serde(rename = "_BOOT_ID")]
    boot_id: String,
    #[serde(rename = "KERNEL_USEC")]
    #[serde_as(as = "DisplayFromStr")]
    kernel_usec: u64,
    #[serde(rename = "INITRD_USEC")]
    #[serde_as(as = "Option<DisplayFromStr>")]
    initrd_usec: Option<u64>,
    #[serde(rename = "USERSPACE_USEC")]
    #[serde_as(as = "DisplayFromStr")]
    userspace_usec: u64,
}

impl StartupFinishedRecord {
    fn os_startup(&self) -> OsStartupPhases {
        OsStartupPhases {
            kernel: Duration::from_micros(self.kernel_usec),
            initrd: self
                .initrd_usec
                .map_or(InitrdPhase::Skipped, |initrd_usec| {
                    InitrdPhase::Ran(Duration::from_micros(initrd_usec))
                }),
            userspace: Duration::from_micros(self.userspace_usec),
        }
    }
}

pub fn read_previous_os_startup() -> io::Result<Option<OsStartupPhases>> {
    let current_boot_id = Id128::from_boot()?.to_string();
    let mut journal = OpenOptions::default().system(true).open()?;
    MessageId::STARTUP_FINISHED.add_match(&mut journal)?;
    journal.match_add("_PID", SERVICE_MANAGER_PID)?;
    journal.seek_tail()?;
    while let Some(entry) = journal.previous_entry()? {
        let decoded = decode_text_fields::<StartupFinishedRecord, _, _>(entry)
            .inspect_err(|error| {
                tracing::debug!("systemd startup history: malformed record: {error}");
            })
            .ok()
            .filter(|record| record.boot_id != current_boot_id);
        if let Some(record) = decoded {
            return Ok(Some(record.os_startup()));
        }
    }
    Ok(None)
}
