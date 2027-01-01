use std::{
    env, io,
    process::{Command, ExitStatus, Stdio},
    string::FromUtf8Error,
};

use clap::Args;

const BINARY_CACHE_NAME: &str = "sottomano-tangled";
const CACHIX_CREDENTIAL_VARIABLES: [&str; 2] = ["CACHIX_AUTH_TOKEN", "CACHIX_SIGNING_KEY"];
const FETCHED_COMMIT_DEPTH: &str = "--depth=100";

#[derive(Debug, Args)]
pub struct CachedInstallables {
    #[arg(
        required = true,
        help = "Flake installables to build and push, such as `.#checks.x86_64-linux.cargo-test`."
    )]
    installables: Vec<String>,
}

#[derive(Debug, Args)]
pub struct CommitRangeBase {
    #[arg(help = "Branch on the `origin` remote that the checked commits are based on.")]
    base_branch: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ContinuousIntegrationError {
    #[error("starting `{program}`: {source}")]
    ProgramNotStarted {
        program: &'static str,
        source: io::Error,
    },
    #[error("`{program}` ended with {exit_status}")]
    ProgramFailed {
        program: &'static str,
        exit_status: ExitStatus,
    },
    #[error("`{program}` printed text that is not UTF-8: {source}")]
    OutputNotUtf8 {
        program: &'static str,
        source: FromUtf8Error,
    },
}

fn run_to_completion(
    program: &'static str,
    program_command: &mut Command,
) -> Result<(), ContinuousIntegrationError> {
    let exit_status = program_command
        .status()
        .map_err(|source| ContinuousIntegrationError::ProgramNotStarted { program, source })?;
    if exit_status.success() {
        Ok(())
    } else {
        Err(ContinuousIntegrationError::ProgramFailed {
            program,
            exit_status,
        })
    }
}

fn printed_lines(
    program: &'static str,
    program_command: &mut Command,
) -> Result<Vec<String>, ContinuousIntegrationError> {
    let finished_program = program_command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|source| ContinuousIntegrationError::ProgramNotStarted { program, source })?;
    if !finished_program.status.success() {
        return Err(ContinuousIntegrationError::ProgramFailed {
            program,
            exit_status: finished_program.status,
        });
    }
    let printed_text = String::from_utf8(finished_program.stdout)
        .map_err(|source| ContinuousIntegrationError::OutputNotUtf8 { program, source })?;
    Ok(printed_text.lines().map(str::to_owned).collect())
}

fn nix_build(build_flag: &str, installables: &[String]) -> Command {
    let mut nix_command = Command::new("nix");
    nix_command
        .args(["build", "--quiet", "--no-link", build_flag])
        .args(installables);
    nix_command
}

fn cachix_credentials_present() -> bool {
    CACHIX_CREDENTIAL_VARIABLES
        .iter()
        .any(|variable| env::var_os(variable).is_some_and(|credential| !credential.is_empty()))
}

pub fn build_and_cache(
    cached_installables: &CachedInstallables,
) -> Result<(), ContinuousIntegrationError> {
    run_to_completion(
        "nix",
        &mut nix_build("--print-build-logs", &cached_installables.installables),
    )?;
    if !cachix_credentials_present() {
        println!("This run has no Cachix credentials, so nothing is uploaded.");
        return Ok(());
    }
    let built_store_paths = printed_lines(
        "nix",
        &mut nix_build("--print-out-paths", &cached_installables.installables),
    )?;
    run_to_completion(
        "cachix",
        Command::new("cachix")
            .args(["push", BINARY_CACHE_NAME])
            .args(built_store_paths),
    )
}

pub fn check_commit_messages(
    commit_range_base: &CommitRangeBase,
) -> Result<(), ContinuousIntegrationError> {
    run_to_completion(
        "git",
        Command::new("git")
            .args(["fetch", "--quiet", FETCHED_COMMIT_DEPTH, "origin"])
            .arg(&commit_range_base.base_branch),
    )?;
    let merge_base_commits = printed_lines(
        "git",
        Command::new("git").args(["merge-base", "FETCH_HEAD", "HEAD"]),
    )?;
    let checked_commit_range = format!("{}..HEAD", merge_base_commits.concat());
    run_to_completion(
        "convco",
        Command::new("convco").args(["check", checked_commit_range.as_str()]),
    )
}
