use std::{error::Error, fmt, fs, io, path::Path, process::ExitCode};

use clap::{Parser, Subcommand, ValueEnum};
use sottomano_toml_config::default_config_toml;
use toml::ser;

use crate::{
    continuous_integration::{
        CachedInstallables, CommitRangeBase, ContinuousIntegrationError, build_and_cache,
        check_commit_messages,
    },
    documentation_site::{
        DocumentationSiteError, DocumentationSiteSources, build_documentation_site,
    },
    icon_set_fetching::{IconSetFetchError, fetch_icon_sets},
};

mod continuous_integration;
mod documentation_site;
mod icon_set_fetching;

const WORKSPACE_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const CONFIGURATION_DOCS: &str = "docs/configuration.md";

#[derive(Debug, Parser)]
#[command(name = "xtask", about = "Repository maintenance tasks for sottomano.")]
struct XtaskCommandLine {
    #[command(subcommand)]
    task: MaintenanceTask,
}

#[derive(Debug, Subcommand)]
enum MaintenanceTask {
    #[command(about = "Regenerate the full default config section of docs/configuration.md.")]
    UpdateConfigDocs {
        #[arg(
            long = "check",
            value_enum,
            num_args = 0,
            default_value = "write",
            default_missing_value = "check",
            help = "Fail when the section is stale instead of rewriting the file."
        )]
        docs_mode: DocsMode,
    },
    #[command(about = "Download the icon sets pinned in icon-sets.toml into target/icon-sets.")]
    FetchIconSets,
    #[command(
        about = "Build the documentation site with its recordings and subset fonts, then check \
                 its links."
    )]
    DocumentationSite(DocumentationSiteSources),
    #[command(
        about = "Build flake installables and push them to the binary cache when Cachix \
                 credentials are set."
    )]
    BuildAndCache(CachedInstallables),
    #[command(about = "Check that the commits since a base branch follow the commit convention.")]
    CheckCommitMessages(CommitRangeBase),
}

struct GeneratedSection {
    start_marker: &'static str,
    end_marker: &'static str,
}

const DEFAULT_CONFIG_SECTION: GeneratedSection = GeneratedSection {
    start_marker: "<!-- default-config:start -->",
    end_marker: "<!-- default-config:end -->",
};

#[derive(Debug)]
enum SectionSpliceError {
    MarkerMissing(&'static str),
    MarkerRepeated(&'static str),
    MarkersReversed,
}

impl fmt::Display for SectionSpliceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SectionSpliceError::MarkerMissing(marker) => {
                write!(formatter, "{CONFIGURATION_DOCS} has no `{marker}` line")
            }
            SectionSpliceError::MarkerRepeated(marker) => {
                write!(
                    formatter,
                    "{CONFIGURATION_DOCS} has `{marker}` more than once"
                )
            }
            SectionSpliceError::MarkersReversed => write!(
                formatter,
                "{CONFIGURATION_DOCS} closes the generated section before opening it"
            ),
        }
    }
}

impl Error for SectionSpliceError {}

impl GeneratedSection {
    fn unique_offset(markdown: &str, marker: &'static str) -> Result<usize, SectionSpliceError> {
        let offset = markdown
            .find(marker)
            .ok_or(SectionSpliceError::MarkerMissing(marker))?;
        match markdown.matches(marker).count() {
            1 => Ok(offset),
            _ => Err(SectionSpliceError::MarkerRepeated(marker)),
        }
    }

    fn spliced_markdown(
        &self,
        markdown: &str,
        generated_body: &str,
    ) -> Result<String, SectionSpliceError> {
        let content_start =
            Self::unique_offset(markdown, self.start_marker)? + self.start_marker.len();
        let content_end = Self::unique_offset(markdown, self.end_marker)?;
        if content_end < content_start {
            return Err(SectionSpliceError::MarkersReversed);
        }
        Ok(format!(
            "{}\n{}\n{}",
            &markdown[..content_start],
            generated_body.trim_end(),
            &markdown[content_end..]
        ))
    }
}

#[derive(Debug, thiserror::Error)]
enum XtaskFailure {
    #[error("printing the default configuration: {0}")]
    DefaultConfig(#[from] ser::Error),
    #[error("{CONFIGURATION_DOCS}: {source}")]
    ConfigurationDocs { source: io::Error },
    #[error("{0}")]
    SectionSplice(#[from] SectionSpliceError),
    #[error("{0}")]
    IconSets(#[from] IconSetFetchError),
    #[error("{0}")]
    DocumentationSite(#[from] DocumentationSiteError),
    #[error("{0}")]
    ContinuousIntegration(#[from] ContinuousIntegrationError),
}

fn fenced_default_config() -> Result<String, ser::Error> {
    Ok(format!(
        "```toml\n{}\n```",
        default_config_toml()?.trim_end()
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DocsMode {
    Check,
    Write,
}

fn update_config_docs(docs_mode: DocsMode) -> Result<ExitCode, XtaskFailure> {
    let docs_path = Path::new(WORKSPACE_ROOT).join(CONFIGURATION_DOCS);
    let current_markdown = fs::read_to_string(&docs_path)
        .map_err(|source| XtaskFailure::ConfigurationDocs { source })?;
    let updated_markdown =
        DEFAULT_CONFIG_SECTION.spliced_markdown(&current_markdown, &fenced_default_config()?)?;
    if updated_markdown == current_markdown {
        println!("{CONFIGURATION_DOCS} already shows the current default config");
        return Ok(ExitCode::SUCCESS);
    }
    if docs_mode == DocsMode::Check {
        eprintln!(
            "{CONFIGURATION_DOCS} shows an outdated default config; run `cargo xtask \
             update-config-docs`"
        );
        return Ok(ExitCode::FAILURE);
    }
    fs::write(&docs_path, updated_markdown)
        .map_err(|source| XtaskFailure::ConfigurationDocs { source })?;
    println!("updated the default config in {CONFIGURATION_DOCS}");
    Ok(ExitCode::SUCCESS)
}

fn main() -> Result<ExitCode, XtaskFailure> {
    match XtaskCommandLine::parse().task {
        MaintenanceTask::UpdateConfigDocs { docs_mode } => update_config_docs(docs_mode),
        MaintenanceTask::FetchIconSets => {
            fetch_icon_sets(Path::new(WORKSPACE_ROOT))?;
            Ok(ExitCode::SUCCESS)
        }
        MaintenanceTask::DocumentationSite(site_sources) => {
            build_documentation_site(&site_sources)?;
            Ok(ExitCode::SUCCESS)
        }
        MaintenanceTask::BuildAndCache(cached_installables) => {
            build_and_cache(&cached_installables)?;
            Ok(ExitCode::SUCCESS)
        }
        MaintenanceTask::CheckCommitMessages(commit_range_base) => {
            check_commit_messages(&commit_range_base)?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
