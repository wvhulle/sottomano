use std::{fs, path::Path};

use procfs::process::Process as Proc;
use serde::Deserialize;
use sottomano_ctl::system_ids::{ProcessId, ProcessParent};

const GREETD_DEFAULT_CONFIG: &str = "/etc/greetd/config.toml";

#[derive(Deserialize)]
struct GreetdConfig {
    default_session: GreeterSession,
}

#[derive(Deserialize)]
struct GreeterSession {
    command: String,
}

pub fn greeter_program(session_worker_pid: ProcessId) -> Option<String> {
    let worker = Proc::try_from(session_worker_pid)
        .inspect_err(|proc_failure| {
            tracing::debug!(%session_worker_pid, error = %proc_failure, "greeter program: session worker unreadable");
        })
        .ok()?;
    let worker_stat = worker
        .stat()
        .inspect_err(|stat_failure| {
            tracing::debug!(%session_worker_pid, error = %stat_failure, "greeter program: session worker stat unreadable");
        })
        .ok()?;
    let ProcessParent::Spawned(worker_parent_id) = ProcessParent::from(&worker_stat) else {
        return None;
    };
    let greetd = Proc::try_from(worker_parent_id)
        .inspect_err(|proc_failure| {
            tracing::debug!(%worker_parent_id, error = %proc_failure, "greeter program: parent unreadable");
        })
        .ok()?;
    let greetd_stat = greetd
        .stat()
        .inspect_err(|stat_failure| {
            tracing::debug!(%worker_parent_id, error = %stat_failure, "greeter program: parent stat unreadable");
        })
        .ok()?;
    if greetd_stat.comm != "greetd" {
        return None;
    }
    let arguments = greetd
        .cmdline()
        .inspect_err(|cmdline_failure| {
            tracing::warn!(%worker_parent_id, error = %cmdline_failure, "greeter program: greetd command line unreadable");
        })
        .ok()?;
    let config_path = arguments
        .iter()
        .skip_while(|argument| *argument != "--config")
        .nth(1)
        .map_or(GREETD_DEFAULT_CONFIG, String::as_str);
    let config_text = fs::read_to_string(config_path)
        .inspect_err(|read_failure| {
            tracing::warn!(%config_path, error = %read_failure, "greeter program: cannot read greetd config");
        })
        .ok()?;
    let config: GreetdConfig = toml::from_str(&config_text)
        .inspect_err(|parse_failure| {
            tracing::warn!(%config_path, error = %parse_failure, "greeter program: invalid greetd config");
        })
        .ok()?;
    let program = config.default_session.command.split_whitespace().next()?;
    Some(Path::new(program).file_name()?.to_str()?.to_owned())
}
