use std::{fs, io, path::Path};

use sottomano_system_commands::login_session_presence::hibernate_delay_writes::{
    HIBERNATE_DELAY_DROP_IN, HIBERNATE_DELAY_SECONDS,
};

#[derive(Debug, thiserror::Error)]
pub enum HibernateDelayWriteFailure {
    #[error(
        "hibernate delay {delay_seconds}s is outside {}s to {}s",
        HIBERNATE_DELAY_SECONDS.start(),
        HIBERNATE_DELAY_SECONDS.end()
    )]
    OutOfRange { delay_seconds: u64 },
    #[error("writing {HIBERNATE_DELAY_DROP_IN}: {0}")]
    Write(#[from] io::Error),
}

pub fn write(delay_seconds: u64) -> Result<(), HibernateDelayWriteFailure> {
    if !HIBERNATE_DELAY_SECONDS.contains(&delay_seconds) {
        return Err(HibernateDelayWriteFailure::OutOfRange { delay_seconds });
    }
    let drop_in = Path::new(HIBERNATE_DELAY_DROP_IN);
    if let Some(drop_in_directory) = drop_in.parent() {
        fs::create_dir_all(drop_in_directory)?;
    }
    let staging = drop_in.with_extension("conf.staging");
    fs::write(
        &staging,
        format!("[Sleep]\nHibernateDelaySec={delay_seconds}s\n"),
    )?;
    fs::rename(&staging, drop_in)?;
    println!("set the hibernate delay to {delay_seconds}s in {HIBERNATE_DELAY_DROP_IN}");
    Ok(())
}
