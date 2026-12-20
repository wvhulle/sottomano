use std::path::Path;

use procfs::{
    ProcError,
    process::{MountInfo, Process},
};
use sottomano_system_ids::ProcessId;

use crate::{
    qemu_virtual_machines::running_virtual_machines::LaunchContext,
    system_protocol_clients::procfs_process_ancestry::parent_process,
};

const NIX_BUILD_DIRECTORY_PREFIX: &str = "nix-build-";
const DERIVATION_SUFFIX_MARKER: &str = ".drv-";
const NIXOS_TEST_RUN_PREFIX: &str = "vm-test-run-";
const CI_CHECKOUT_MOUNT_PREFIXES: [&str; 2] = ["/workspace/", "/woodpecker/src/"];
const NIX_DAEMON_PROGRAM: &str = "nix-daemon";
const NIX_CLIENT_PROGRAM: &str = "nix";
const UNINFORMATIVE_DIRECTORIES: [&str; 4] = ["/", "/tmp", "/nix", "/build"];

fn derivation_name_in(mount_field: &str) -> Option<&str> {
    let after_prefix = mount_field
        .split('/')
        .find_map(|path_component| path_component.strip_prefix(NIX_BUILD_DIRECTORY_PREFIX))?;
    let derivation_name = &after_prefix[..after_prefix.find(DERIVATION_SUFFIX_MARKER)?];
    Some(
        derivation_name
            .strip_prefix(NIXOS_TEST_RUN_PREFIX)
            .unwrap_or(derivation_name),
    )
}

fn checkout_repository_in(mount_point: &str) -> Option<&str> {
    CI_CHECKOUT_MOUNT_PREFIXES
        .iter()
        .find_map(|checkout_prefix| mount_point.strip_prefix(checkout_prefix))
        .and_then(|checkout_path| checkout_path.trim_end_matches('/').rsplit('/').next())
        .filter(|repository_name| !repository_name.is_empty())
}

#[must_use]
pub(crate) fn context_in_mounts(mounts: &[MountInfo]) -> Option<String> {
    let built_test = mounts
        .iter()
        .flat_map(|mount| [Some(mount.root.as_str()), mount.mount_point.to_str()])
        .flatten()
        .find_map(derivation_name_in);
    let checked_out_repository = || {
        mounts
            .iter()
            .filter_map(|mount| mount.mount_point.to_str())
            .find_map(checkout_repository_in)
    };
    built_test
        .or_else(checked_out_repository)
        .map(str::to_owned)
}

fn informative_directory_name(working_directory: &Path) -> Option<String> {
    let is_uninformative = UNINFORMATIVE_DIRECTORIES
        .iter()
        .any(|uninformative| working_directory == Path::new(uninformative))
        || working_directory.starts_with("/tmp")
        || working_directory.starts_with("/nix/store");
    if is_uninformative {
        return None;
    }
    working_directory
        .file_name()
        .map(|directory_name| directory_name.display().to_string())
}

fn program_file_name(command_line: &[String]) -> Option<&str> {
    Path::new(command_line.first()?).file_name()?.to_str()
}

fn daemon_client_pid(command_line: &[String]) -> Option<ProcessId> {
    (program_file_name(command_line)? == NIX_DAEMON_PROGRAM)
        .then(|| {
            let client_text = command_line.get(1)?;
            client_text
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::debug!(?client_text, error = %parse_failure, "launch context: nix daemon argument is no client pid");
                })
                .ok()
        })
        .flatten()
}

fn installable_attribute(command_line: &[String]) -> Option<String> {
    if program_file_name(command_line)? != NIX_CLIENT_PROGRAM {
        return None;
    }
    command_line
        .iter()
        .skip(1)
        .filter(|argument| !argument.starts_with('-'))
        .find_map(|argument| argument.split_once('#'))
        .and_then(|(_, attribute_path)| attribute_path.rsplit('.').next())
        .filter(|attribute_name| !attribute_name.is_empty())
        .map(str::to_owned)
}

fn ancestor_context(pid: ProcessId) -> Option<String> {
    let mut current_pid = pid;
    loop {
        let process = match Process::try_from(current_pid) {
            Ok(process) => process,
            Err(ProcError::NotFound(_)) => return None,
            Err(open_failure) => {
                tracing::debug!(%current_pid, error = %open_failure, "launch context: cannot open process");
                return None;
            }
        };
        let command_line = process.cmdline().unwrap_or_else(|cmdline_failure| {
            tracing::debug!(%current_pid, error = %cmdline_failure, "launch context: cannot read command line of process");
            Vec::new()
        });
        if let Some(attribute_name) = installable_attribute(&command_line) {
            return Some(attribute_name);
        }
        match process.cwd() {
            Ok(working_directory) => {
                if let Some(directory_name) = informative_directory_name(&working_directory) {
                    return Some(directory_name);
                }
            }
            Err(cwd_failure) => {
                tracing::debug!(%current_pid, error = %cwd_failure, "launch context: cannot read working directory of process");
            }
        }
        current_pid = daemon_client_pid(&command_line).or_else(|| parent_process(current_pid))?;
    }
}

#[must_use]
pub(crate) fn traced_launch_context(pid: ProcessId) -> LaunchContext {
    Process::try_from(pid)
        .and_then(|process| process.mountinfo())
        .inspect_err(|mountinfo_failure| {
            tracing::debug!(%pid, error = %mountinfo_failure, "launch context: cannot read mountinfo of process");
        })
        .ok()
        .and_then(|mounts| context_in_mounts(&mounts.0))
        .or_else(|| ancestor_context(pid))
        .map_or(LaunchContext::Unidentified, LaunchContext::Named)
}

#[cfg(test)]
mod tests {
    use procfs::{FromBufRead, process::MountInfos};

    use super::context_in_mounts;

    #[test]
    fn a_vm_in_a_nix_build_is_named_after_its_test() {
        let mountinfo_text = "\
            612 598 0:31 / / rw,relatime - tmpfs none rw\n640 612 259:2 \
                              /nix/var/nix/builds/nix-build-vm-test-run-bindrune-pairing.drv-0/\
                              build /build rw - ext4 /dev/nvme0n1p2 rw\n";
        let mounts = MountInfos::from_buf_read(mountinfo_text.as_bytes())
            .expect("the sample mountinfo parses");
        assert_eq!(
            context_in_mounts(&mounts.0).as_deref(),
            Some("bindrune-pairing")
        );
    }
}
