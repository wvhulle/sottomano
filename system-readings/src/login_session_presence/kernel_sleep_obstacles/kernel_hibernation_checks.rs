use std::{ffi::OsStr, fs, io, os::unix::ffi::OsStrExt};

use sottomano_system_ids::ProcessId;
use tokio::{process::Command, task::spawn_blocking};

use super::{KernelHibernation, SecretMemoryHolder, WindowOwnership};
use crate::{
    desktop_windows_apps::process_tree_inspection::{CgroupScope, launch},
    login_session_presence::cgroup_inhibitor_app_names::InhibitorAppNames,
    non_empty_text::non_empty,
};

const HIBERNATION_MODES_PATH: &str = "/sys/power/disk";

const KERNEL_LOCKDOWN_PATH: &str = "/sys/kernel/security/lockdown";

const SECRET_MEMORY_HELPER: &str = "sottomano-secret-memory-holders";

pub(super) fn read_kernel_text(path: &str) -> String {
    match fs::read_to_string(path) {
        Ok(kernel_text) => kernel_text,
        Err(read_failure) if read_failure.kind() == io::ErrorKind::NotFound => String::new(),
        Err(read_failure) => {
            tracing::warn!(%path, error = %read_failure, "sleep obstacles: kernel file is unreadable");
            String::new()
        }
    }
}

pub(super) async fn read_kernel_hibernation(
    app_names: &InhibitorAppNames,
    window_pids: &[ProcessId],
) -> KernelHibernation {
    if HibernationModes::from(read_kernel_text(HIBERNATION_MODES_PATH).as_str())
        == HibernationModes::Offered
    {
        return KernelHibernation::Allowed;
    }
    if let Some(flag) = procfs::cmdline()
        .inspect_err(|cmdline_failure| {
            tracing::warn!(error = %cmdline_failure, "sleep obstacles: kernel command line is unreadable");
        })
        .ok()
        .and_then(|boot_arguments| disabling_boot_flag(&boot_arguments))
    {
        return KernelHibernation::DisabledByBootFlag(flag);
    }
    if let Some(level) = active_lockdown_level(&read_kernel_text(KERNEL_LOCKDOWN_PATH)) {
        return KernelHibernation::DisabledByLockdown(level);
    }
    match secret_memory_scan().await {
        SecretMemoryScan::Unavailable => KernelHibernation::DisabledWithoutInspection,
        SecretMemoryScan::Scanned(pids) if pids.is_empty() => {
            KernelHibernation::DisabledForUnidentifiedCause
        }
        SecretMemoryScan::Scanned(pids) => KernelHibernation::DisabledBySecretMemory(
            secret_memory_holders(&pids, app_names, &window_owners(window_pids.to_vec()).await),
        ),
    }
}

enum SecretMemoryScan {
    Scanned(Vec<ProcessId>),
    Unavailable,
}

async fn secret_memory_scan() -> SecretMemoryScan {
    match Command::new(SECRET_MEMORY_HELPER).output().await {
        Ok(output) if output.status.success() => match String::from_utf8(output.stdout) {
            Ok(helper_output) => SecretMemoryScan::Scanned(pids_in_helper_output(&helper_output)),
            Err(encoding_failure) => {
                tracing::warn!(error = %encoding_failure, "sleep obstacles: secret memory helper output is not utf-8");
                SecretMemoryScan::Unavailable
            }
        },
        Ok(failed_output) => {
            tracing::warn!(
                status = %failed_output.status,
                stderr = OsStr::from_bytes(&failed_output.stderr).display().to_string().trim(),
                "sleep obstacles: secret memory helper failed"
            );
            SecretMemoryScan::Unavailable
        }
        Err(launch_failure) if launch_failure.kind() == io::ErrorKind::NotFound => {
            tracing::debug!("sleep obstacles: secret memory helper is not installed");
            SecretMemoryScan::Unavailable
        }
        Err(launch_failure) => {
            tracing::warn!(error = %launch_failure, "sleep obstacles: secret memory helper did not start");
            SecretMemoryScan::Unavailable
        }
    }
}

fn secret_memory_holders(
    pids: &[ProcessId],
    app_names: &InhibitorAppNames,
    window_owners: &CompositorWindows,
) -> Vec<SecretMemoryHolder> {
    let mut holders: Vec<SecretMemoryHolder> = pids
        .iter()
        .map(|pid| SecretMemoryHolder {
            name: app_names
                .process_app_name(*pid)
                .unwrap_or_else(|| format!("Process {pid}")),
            pid: *pid,
            window_ownership: window_owners.window_ownership(*pid),
        })
        .collect();
    holders.sort_by(|earlier, later| {
        (earlier.name.as_str(), earlier.pid).cmp(&(later.name.as_str(), later.pid))
    });
    holders
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CompositorWindows {
    Listed(WindowOwners),
    Unavailable,
}

impl CompositorWindows {
    fn window_ownership(&self, pid: ProcessId) -> WindowOwnership {
        match self {
            Self::Listed(owners) => owners.window_ownership(pid, &process_scope(pid)),
            Self::Unavailable => WindowOwnership::OwnsWindow,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct WindowOwners {
    window_pids: Vec<ProcessId>,
    window_scopes: Vec<String>,
}

impl WindowOwners {
    fn window_ownership(&self, pid: ProcessId, scope: &CgroupScope) -> WindowOwnership {
        let owns = self.window_pids.contains(&pid)
            || matches!(scope, CgroupScope::Unit(unit) if self.window_scopes.contains(unit));
        if owns {
            WindowOwnership::OwnsWindow
        } else {
            WindowOwnership::Windowless
        }
    }
}

fn process_scope(pid: ProcessId) -> CgroupScope {
    launch(pid).map_or(CgroupScope::Unreported, |launched| launched.scope)
}

async fn window_owners(window_pids: Vec<ProcessId>) -> CompositorWindows {
    spawn_blocking(move || listed_window_owners(window_pids))
        .await
        .unwrap_or_else(|join_failure| {
            tracing::warn!(error = %join_failure, "sleep obstacles: window owner lookup did not finish");
            CompositorWindows::Unavailable
        })
}

fn listed_window_owners(window_pids: Vec<ProcessId>) -> CompositorWindows {
    let window_scopes = window_pids
        .iter()
        .filter_map(|pid| match process_scope(*pid) {
            CgroupScope::Unit(unit) => Some(unit),
            CgroupScope::Unreported => None,
        })
        .filter(|scope| scope.starts_with("app-"))
        .collect();
    CompositorWindows::Listed(WindowOwners {
        window_pids,
        window_scopes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HibernationModes {
    Disabled,
    Offered,
}

impl From<&str> for HibernationModes {
    fn from(hibernation_modes: &str) -> Self {
        if hibernation_modes.contains("[disabled]") {
            HibernationModes::Disabled
        } else {
            HibernationModes::Offered
        }
    }
}

fn disabling_boot_flag(boot_arguments: &[String]) -> Option<String> {
    boot_arguments
        .iter()
        .find(|argument| matches!(argument.as_str(), "nohibernate" | "hibernate=no"))
        .cloned()
}

fn active_lockdown_level(lockdown_levels: &str) -> Option<String> {
    lockdown_levels
        .split_whitespace()
        .find_map(|level| level.strip_prefix('[')?.strip_suffix(']'))
        .filter(|level| *level != "none")
        .and_then(|level| non_empty(level.to_owned()))
}

fn pids_in_helper_output(helper_output: &str) -> Vec<ProcessId> {
    helper_output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| {
            line.parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(?line, error = %parse_failure, "sleep obstacles: secret memory helper printed invalid pid");
                })
                .ok()
        })
        .collect()
}
