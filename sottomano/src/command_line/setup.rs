use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{self, ExitStatus},
};

use clap::{Args, Subcommand, ValueEnum};

use super::system_files::{FeatureGrant, FileLayout, SystemFeature, feature_files};
use crate::runtime_tools::{DistroPackage, PackageManager, RuntimeTools as BundledRuntimeTools};

#[derive(Debug, thiserror::Error)]
pub enum SetupFailure {
    #[error("detecting the admin group: {0}")]
    AdminGroup(#[source] io::Error),
    #[error("creating {}: {source}", directory.display())]
    CreateDirectory {
        directory: PathBuf,
        source: io::Error,
    },
    #[error("writing {} needs root; rerun under sudo or pass --print first", path.display())]
    NeedsRoot { path: PathBuf },
    #[error("writing {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("removing {}: {source}", path.display())]
    Remove { path: PathBuf, source: io::Error },
    #[error("a setup step has an empty command")]
    EmptyCommand,
    #[error("running `{command}` failed: {source}")]
    Spawn { command: String, source: io::Error },
    #[error("`{command}` failed with {status}")]
    CommandFailed { command: String, status: ExitStatus },
}

#[derive(Debug, Args)]
pub struct SetupArguments {
    #[arg(long, help = "Print what would be done instead of doing it.")]
    print: bool,
    #[arg(
        long,
        value_enum,
        value_delimiter = ',',
        help = "Leave this step out; repeatable or comma-separated."
    )]
    skip: Vec<SetupStepName>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SetupStepName {
    #[value(name = "runtime-tools")]
    RuntimeTools,
    Rapl,
    #[value(name = "amd-uncore")]
    AmdUncore,
    Journal,
}

#[derive(Debug, Subcommand)]
pub enum DistroSetupCommand {
    #[command(about = "Ubuntu: the sudo group and apt runtime tools.")]
    Ubuntu(SetupArguments),
    #[command(about = "Fedora: the wheel group, dnf runtime tools and tuned-ppd.")]
    Fedora(SetupArguments),
    #[command(
        about = "Any other distribution: an auto-detected admin group and no packages; the \n                 runtime tools come from its own package manager."
    )]
    Linux(SetupArguments),
}

impl DistroSetupCommand {
    fn arguments(&self) -> &SetupArguments {
        match self {
            DistroSetupCommand::Ubuntu(arguments)
            | DistroSetupCommand::Fedora(arguments)
            | DistroSetupCommand::Linux(arguments) => arguments,
        }
    }

    fn distro_setup(&self) -> io::Result<DistroSetup> {
        Ok(match self {
            DistroSetupCommand::Ubuntu(_) => DistroSetup {
                admin_group: "sudo".to_string(),
                runtime_tools: RuntimeTools::InstalledBy(PackageManager::Apt),
            },
            DistroSetupCommand::Fedora(_) => DistroSetup {
                admin_group: "wheel".to_string(),
                runtime_tools: RuntimeTools::InstalledBy(PackageManager::Dnf),
            },
            DistroSetupCommand::Linux(_) => DistroSetup {
                admin_group: auto_detected_admin_group()?,
                runtime_tools: RuntimeTools::LeftToUser,
            },
        })
    }
}

const FILES_FROM_EARLIER_SETUPS: [&str; 3] = [
    "/etc/udev/rules.d/90-sottomano.rules",
    "/etc/modules-load.d/sottomano.conf",
    "/etc/sysctl.d/90-sottomano.conf",
];

enum SetupStep {
    WriteFile {
        path: PathBuf,
        contents: String,
    },
    RemoveFile {
        path: PathBuf,
    },
    RunCommand {
        summary: String,
        argv: Vec<String>,
        failure: CommandFailure,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CommandFailure {
    Fatal,
    AppliesAtNextBoot,
}

fn run_command_step(summary: &str, argv: &[&str], failure: CommandFailure) -> SetupStep {
    SetupStep::RunCommand {
        summary: summary.to_string(),
        argv: argv
            .iter()
            .map(|argument| (**argument).to_string())
            .collect(),
        failure,
    }
}

struct DistroSetup {
    admin_group: String,
    runtime_tools: RuntimeTools,
}

enum RuntimeTools {
    InstalledBy(PackageManager),
    LeftToUser,
}

fn install_argv(package_manager: PackageManager) -> Vec<String> {
    let program = match package_manager {
        PackageManager::Apt => "apt",
        PackageManager::Dnf => "dnf",
    };
    let mut argv = vec![program.to_owned(), "install".to_owned(), "-y".to_owned()];
    for package in BundledRuntimeTools::bundled().packages_for(package_manager) {
        match package {
            DistroPackage::Packaged(package_name) => argv.push(package_name.clone()),
            DistroPackage::Unpackaged { unpackaged } => println!("# note: {unpackaged}"),
        }
    }
    argv
}

fn auto_detected_admin_group() -> io::Result<String> {
    let group_database = fs::read_to_string("/etc/group")?;
    if group_database
        .lines()
        .any(|group_line| group_line.starts_with("wheel:"))
    {
        Ok("wheel".to_string())
    } else {
        Ok("sudo".to_string())
    }
}

fn login_user() -> Option<String> {
    match env::var("SUDO_USER").or_else(|_| env::var("USER")) {
        Ok(user) => Some(user).filter(|user| user != "root"),
        Err(env::VarError::NotPresent) => None,
        Err(unreadable_variable) => {
            tracing::warn!("setup: login user variable is unreadable: {unreadable_variable}");
            None
        }
    }
}

fn system_file_steps(distro_setup: &DistroSetup, skipped: &[SetupStepName]) -> Vec<SetupStep> {
    let grant = FeatureGrant {
        group: &distro_setup.admin_group,
        coreutils_bin: Path::new("/bin"),
        executable: Path::new("/usr/bin/sottomano"),
    };
    let wanted_features = [
        (SystemFeature::DriveTemperature, None),
        (SystemFeature::Rapl, Some(SetupStepName::Rapl)),
        (SystemFeature::X3dPreference, None),
        (SystemFeature::CacheCounters, Some(SetupStepName::AmdUncore)),
    ];
    wanted_features
        .into_iter()
        .filter(|(_, skip_name)| skip_name.is_none_or(|skip_name| !skipped.contains(&skip_name)))
        .flat_map(|(feature, _)| feature_files(feature, &grant))
        .map(|file| SetupStep::WriteFile {
            path: file.path_under(Path::new("/"), FileLayout::Etc),
            contents: file.contents,
        })
        .collect()
}

fn setup_steps(distro_setup: &DistroSetup, skipped: &[SetupStepName]) -> Vec<SetupStep> {
    let amd_uncore = !skipped.contains(&SetupStepName::AmdUncore);
    let mut steps: Vec<SetupStep> = FILES_FROM_EARLIER_SETUPS
        .iter()
        .map(|earlier_file| SetupStep::RemoveFile {
            path: PathBuf::from(earlier_file),
        })
        .collect();
    steps.extend(system_file_steps(distro_setup, skipped));
    steps.extend([run_command_step(
        "load drivetemp now",
        &["modprobe", "drivetemp"],
        CommandFailure::AppliesAtNextBoot,
    )]);
    if amd_uncore {
        steps.push(run_command_step(
            "load amd_uncore now",
            &["modprobe", "amd_uncore"],
            CommandFailure::AppliesAtNextBoot,
        ));
    }
    if let RuntimeTools::InstalledBy(runtime_tools) = distro_setup.runtime_tools
        && !skipped.contains(&SetupStepName::RuntimeTools)
    {
        let runtime_tools_argv = install_argv(runtime_tools);
        steps.push(SetupStep::RunCommand {
            summary: "install the tools and services the widgets call".to_string(),
            argv: runtime_tools_argv,
            failure: CommandFailure::Fatal,
        });
    }
    steps.push(run_command_step(
        "reload the udev rules and trigger them",
        &["udevadm", "control", "--reload"],
        CommandFailure::AppliesAtNextBoot,
    ));
    steps.push(run_command_step(
        "apply the new udev rules to present devices",
        &["udevadm", "trigger"],
        CommandFailure::AppliesAtNextBoot,
    ));
    if !skipped.contains(&SetupStepName::Journal) {
        if let Some(user) = login_user() {
            steps.push(SetupStep::RunCommand {
                summary: format!(
                    "add {user} to the systemd-journal group (takes effect at the next login)"
                ),
                argv: vec![
                    "usermod".to_string(),
                    "-aG".to_string(),
                    "systemd-journal".to_string(),
                    user,
                ],
                failure: CommandFailure::Fatal,
            });
        } else {
            println!(
                "# skipping the journal group: no invoking user found in SUDO_USER or USER; pass \
                 --skip journal to silence this note"
            );
            println!();
        }
    }
    steps
}

fn print_steps(steps: &[SetupStep]) {
    for step in steps {
        match step {
            SetupStep::WriteFile { path, contents } => {
                println!("# write {}", path.display());
                println!("{}", contents.trim_end());
                println!();
            }
            SetupStep::RemoveFile { path } => {
                println!(
                    "# remove {}, which an earlier sottomano setup wrote",
                    path.display()
                );
                println!();
            }
            SetupStep::RunCommand { summary, argv, .. } => {
                println!("# {summary}");
                println!("$ {}", argv.join(" "));
                println!();
            }
        }
    }
}

fn apply_step(step: &SetupStep) -> Result<(), SetupFailure> {
    match step {
        SetupStep::RemoveFile { path } => match fs::remove_file(path) {
            Ok(()) => println!("removed {}", path.display()),
            Err(remove_error) if remove_error.kind() == io::ErrorKind::NotFound => {}
            Err(remove_error) => {
                return Err(SetupFailure::Remove {
                    path: path.clone(),
                    source: remove_error,
                });
            }
        },
        SetupStep::WriteFile { path, contents } => {
            if let Ok(existing_contents) = fs::read_to_string(path)
                && existing_contents == *contents
            {
                println!("{} already matches; left as is", path.display());
                return Ok(());
            }
            if let Some(parent_directory) = path.parent() {
                fs::create_dir_all(parent_directory).map_err(|source| {
                    SetupFailure::CreateDirectory {
                        directory: parent_directory.to_path_buf(),
                        source,
                    }
                })?;
            }
            fs::write(path, contents).map_err(|write_error| {
                if write_error.kind() == io::ErrorKind::PermissionDenied {
                    SetupFailure::NeedsRoot { path: path.clone() }
                } else {
                    SetupFailure::Write {
                        path: path.clone(),
                        source: write_error,
                    }
                }
            })?;
            println!("wrote {}", path.display());
        }
        SetupStep::RunCommand {
            summary,
            argv,
            failure,
        } => {
            let [program, arguments @ ..] = argv.as_slice() else {
                return Err(SetupFailure::EmptyCommand);
            };
            println!("{summary}");
            let command_result = process::Command::new(program).args(arguments).status();
            let command_status = match command_result {
                Ok(command_status) => command_status,
                Err(spawn_error) => match failure {
                    CommandFailure::Fatal => {
                        return Err(SetupFailure::Spawn {
                            command: argv.join(" "),
                            source: spawn_error,
                        });
                    }
                    CommandFailure::AppliesAtNextBoot => {
                        println!(
                            "warning: `{}` failed ({spawn_error}); the written files apply at the \
                             next boot",
                            argv.join(" ")
                        );
                        return Ok(());
                    }
                },
            };
            if !command_status.success() {
                match failure {
                    CommandFailure::Fatal => {
                        return Err(SetupFailure::CommandFailed {
                            command: argv.join(" "),
                            status: command_status,
                        });
                    }
                    CommandFailure::AppliesAtNextBoot => {
                        println!(
                            "warning: `{}` failed with {command_status}; the written files apply \
                             at the next boot",
                            argv.join(" ")
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn run(distro: &DistroSetupCommand) -> Result<(), SetupFailure> {
    let arguments = distro.arguments();
    let distro_setup = distro.distro_setup().map_err(SetupFailure::AdminGroup)?;
    let steps = setup_steps(&distro_setup, &arguments.skip);
    if !skipped(arguments, SetupStepName::Rapl) {
        println!(
            "# note: the RAPL energy counters become world-readable, which is the PLATYPUS power \
             side channel; skip it with `--skip rapl` on machines shared with untrusted users"
        );
        println!();
    }
    if arguments.print {
        print_steps(&steps);
        return Ok(());
    }
    for step in &steps {
        apply_step(step)?;
    }
    println!("sottomano system setup done");
    Ok(())
}

fn skipped(arguments: &SetupArguments, step: SetupStepName) -> bool {
    arguments.skip.contains(&step)
}
