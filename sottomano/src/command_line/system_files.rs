use std::{
    fs, io,
    path::{Path, PathBuf},
};

use clap::{Args, ValueEnum};
use sottomano_bottom_end_zone::virtualization_menu::waydroid_container_group::WAYDROID_CONTAINER_UNIT;
use sottomano_system_commands::login_session_presence::hibernate_delay_writes::HIBERNATE_DELAY_UNIT_PREFIX;
use sottomano_system_readings::{
    cpu_memory_compute::amd_x3d_cache_preference::MODE_ATTRIBUTE,
    microvm_guests::MICROVM_UNIT_PREFIX,
};

const EVERY_DEVICE: &str = "*";

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SystemFeature {
    Rapl,
    X3dPreference,
    CacheCounters,
    DriveTemperature,
    ContainerControl,
    HibernateDelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FileLayout {
    Package,
    Etc,
}

#[derive(Debug, Args)]
pub struct SystemFilesArguments {
    #[arg(value_enum)]
    feature: SystemFeature,
    #[arg(long, value_name = "DIR", help = "Directory to write the files under.")]
    into: PathBuf,
    #[arg(
        long,
        value_enum,
        default_value_t = FileLayout::Package,
        help = "package writes lib/ and share/ paths for a package; etc writes etc/ paths for \
                an administrator."
    )]
    layout: FileLayout,
    #[arg(
        long,
        default_value = "wheel",
        help = "Group granted the right, for x3d-preference, container-control and \
                hibernate-delay."
    )]
    group: String,
    #[arg(
        long,
        value_name = "DIR",
        default_value = "/bin",
        help = "Directory holding chmod and chgrp, named in the udev rules."
    )]
    coreutils_bin: PathBuf,
    #[arg(
        long,
        value_name = "PATH",
        default_value = "/usr/bin/sottomano",
        help = "The sottomano executable the hibernate-delay unit runs."
    )]
    executable: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemFileKind {
    UdevRule,
    Tmpfiles,
    ModulesLoad,
    Sysctl,
    PolkitRule,
    SystemdUnit,
}

pub struct SystemFile {
    kind: SystemFileKind,
    file_name: String,
    pub contents: String,
}

impl SystemFile {
    #[must_use]
    pub fn path_under(&self, root: &Path, layout: FileLayout) -> PathBuf {
        let directory = match (layout, self.kind) {
            (FileLayout::Package, SystemFileKind::UdevRule) => "lib/udev/rules.d",
            (FileLayout::Package, SystemFileKind::Tmpfiles) => "lib/tmpfiles.d",
            (FileLayout::Package, SystemFileKind::ModulesLoad) => "lib/modules-load.d",
            (FileLayout::Package, SystemFileKind::Sysctl) => "lib/sysctl.d",
            (FileLayout::Package, SystemFileKind::PolkitRule) => "share/polkit-1/rules.d",
            (FileLayout::Package, SystemFileKind::SystemdUnit) => "lib/systemd/system",
            (FileLayout::Etc, SystemFileKind::UdevRule) => "etc/udev/rules.d",
            (FileLayout::Etc, SystemFileKind::Tmpfiles) => "etc/tmpfiles.d",
            (FileLayout::Etc, SystemFileKind::ModulesLoad) => "etc/modules-load.d",
            (FileLayout::Etc, SystemFileKind::Sysctl) => "etc/sysctl.d",
            (FileLayout::Etc, SystemFileKind::PolkitRule) => "etc/polkit-1/rules.d",
            (FileLayout::Etc, SystemFileKind::SystemdUnit) => "etc/systemd/system",
        };
        root.join(directory).join(&self.file_name)
    }
}

pub struct FeatureGrant<'grant> {
    pub group: &'grant str,
    pub coreutils_bin: &'grant Path,
    pub executable: &'grant Path,
}

fn system_file(kind: SystemFileKind, file_name: &str, contents: String) -> SystemFile {
    SystemFile {
        kind,
        file_name: file_name.to_owned(),
        contents,
    }
}

fn unit_prefix_pattern(unit_prefix: &str) -> String {
    unit_prefix.replace('@', "@[^/]+")
}

fn container_control_files(group: &str) -> Vec<SystemFile> {
    let microvm_units = unit_prefix_pattern(MICROVM_UNIT_PREFIX);
    let waydroid_unit = WAYDROID_CONTAINER_UNIT.replace('.', "\\.");
    vec![system_file(
        SystemFileKind::PolkitRule,
        "50-sottomano-containers.rules",
        format!(
            "polkit.addRule(function (action, subject) {{
  var managedUnit = action.lookup(\"unit\");
  var requestedVerb = action.lookup(\"verb\");
  if (action.id == \"org.freedesktop.systemd1.manage-units\"
      && managedUnit
      && /^((container|systemd-nspawn)@[^/]+\\.service|{microvm_units}\\.service|{waydroid_unit})$/\
             .test(managedUnit)
      && [\"start\", \"stop\", \"restart\"].indexOf(requestedVerb) >= 0
      && subject.isInGroup(\"{group}\")) {{
    return polkit.Result.YES;
  }}
}});
"
        ),
    )]
}

fn hibernate_delay_files(grant: &FeatureGrant<'_>) -> Vec<SystemFile> {
    let group = grant.group;
    let executable = grant.executable.display();
    vec![
        system_file(
            SystemFileKind::SystemdUnit,
            &format!("{HIBERNATE_DELAY_UNIT_PREFIX}.service"),
            format!(
                "[Unit]
Description=Set the suspend-then-hibernate delay to %i seconds

[Service]
Type=oneshot
ExecStart={executable} hibernate-delay write %i
UMask=0022
ProtectSystem=strict
ReadWritePaths=/etc/systemd
ProtectHome=true
PrivateNetwork=true
PrivateTmp=true
NoNewPrivileges=true
CapabilityBoundingSet=
"
            ),
        ),
        system_file(
            SystemFileKind::PolkitRule,
            "50-sottomano-hibernate-delay.rules",
            format!(
                "polkit.addRule(function (action, subject) {{
  var managedUnit = action.lookup(\"unit\");
  if (action.id == \"org.freedesktop.systemd1.manage-units\"
      && managedUnit
      && /^{HIBERNATE_DELAY_UNIT_PREFIX}[1-9][0-9]{{0,5}}\\.service$/.test(managedUnit)
      && action.lookup(\"verb\") == \"start\"
      && subject.isInGroup(\"{group}\")) {{
    return polkit.Result.YES;
  }}
}});
"
            ),
        ),
    ]
}

#[must_use]
pub fn feature_files(feature: SystemFeature, grant: &FeatureGrant<'_>) -> Vec<SystemFile> {
    let coreutils_bin = grant.coreutils_bin.display();
    let group = grant.group;
    match feature {
        SystemFeature::Rapl => vec![system_file(
            SystemFileKind::UdevRule,
            "90-sottomano-rapl.rules",
            format!(
                "ACTION==\"add\", SUBSYSTEM==\"powercap\", KERNEL==\"intel-rapl:*\", \
                 RUN+=\"{coreutils_bin}/chmod 0444 /sys%p/energy_uj\"\n"
            ),
        )],
        SystemFeature::X3dPreference => vec![
            system_file(
                SystemFileKind::UdevRule,
                "90-sottomano-x3d.rules",
                format!(
                    "ACTION==\"add|bind\", SUBSYSTEM==\"platform\", DRIVER==\"amd_x3d_vcache\", \
                     RUN+=\"{coreutils_bin}/chgrp {group} /sys%p/{MODE_ATTRIBUTE}\", \
                     RUN+=\"{coreutils_bin}/chmod 0664 /sys%p/{MODE_ATTRIBUTE}\"\n"
                ),
            ),
            system_file(
                SystemFileKind::Tmpfiles,
                "sottomano-x3d.conf",
                format!(
                    "z /sys/bus/platform/drivers/amd_x3d_vcache/{EVERY_DEVICE}/{MODE_ATTRIBUTE} \
                     0664 root {group} - -\n"
                ),
            ),
        ],
        SystemFeature::CacheCounters => vec![
            system_file(
                SystemFileKind::ModulesLoad,
                "sottomano-uncore.conf",
                "amd_uncore\n".to_owned(),
            ),
            system_file(
                SystemFileKind::Sysctl,
                "90-sottomano-perf.conf",
                "kernel.perf_event_paranoid = 0\n".to_owned(),
            ),
        ],
        SystemFeature::DriveTemperature => vec![system_file(
            SystemFileKind::ModulesLoad,
            "sottomano-drivetemp.conf",
            "drivetemp\n".to_owned(),
        )],
        SystemFeature::ContainerControl => container_control_files(grant.group),
        SystemFeature::HibernateDelay => hibernate_delay_files(grant),
    }
}

#[derive(Debug, thiserror::Error)]
#[error("writing {}: {source}", path.display())]
pub struct SystemFileWriteFailure {
    path: PathBuf,
    source: io::Error,
}

impl SystemFilesArguments {
    pub fn write(&self) -> Result<(), SystemFileWriteFailure> {
        let grant = FeatureGrant {
            group: &self.group,
            coreutils_bin: &self.coreutils_bin,
            executable: &self.executable,
        };
        for file in feature_files(self.feature, &grant) {
            let path = file.path_under(&self.into, self.layout);
            let written = path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(&path, &file.contents));
            written.map_err(|source| SystemFileWriteFailure { path, source })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{FeatureGrant, SystemFeature, feature_files};

    #[test]
    fn udev_rules_match_devices_rather_than_assign_to_them() {
        let grant = FeatureGrant {
            group: "wheel",
            coreutils_bin: Path::new("/bin"),
            executable: Path::new("/usr/bin/sottomano"),
        };
        for feature in [SystemFeature::Rapl, SystemFeature::X3dPreference] {
            for file in feature_files(feature, &grant) {
                for key in ["SUBSYSTEM", "DRIVER", "KERNEL"] {
                    assert!(
                        !file.contents.contains(&format!("{key}=\"")),
                        "{key} must be matched with == in {}",
                        file.contents
                    );
                }
            }
        }
    }
}
