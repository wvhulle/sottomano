use std::{
    env::{self, VarError},
    io,
};

use sottomano_bus_contract::browser_page_reports::{ExtensionTraceLevel, ExtensionVersion};
use tracing_subscriber::{EnvFilter, Layer, fmt, layer::SubscriberExt, util::SubscriberInitExt};

const DEFAULT_LOG_DIRECTIVES: &str = "warn,sottomano_browser_host=info";

fn host_log_filter() -> EnvFilter {
    let environment_directives = match env::var(EnvFilter::DEFAULT_ENV) {
        Ok(directives) => directives,
        Err(VarError::NotPresent) => String::new(),
        Err(VarError::NotUnicode(raw_directives)) => panic!(
            "{} holds non-unicode log directives: {}",
            EnvFilter::DEFAULT_ENV,
            raw_directives.display()
        ),
    };
    EnvFilter::new(format!("{DEFAULT_LOG_DIRECTIVES},{environment_directives}"))
}

pub fn install_host_tracing() {
    match tracing_journald::layer() {
        Ok(journal_layer) => tracing_subscriber::registry()
            .with(
                journal_layer
                    .with_field_prefix(None)
                    .with_filter(host_log_filter()),
            )
            .init(),
        Err(journal_failure) => {
            tracing_subscriber::registry()
                .with(
                    fmt::layer()
                        .with_writer(io::stderr)
                        .with_filter(host_log_filter()),
                )
                .init();
            tracing::warn!(error = %journal_failure, "no journal, logging to the browser console");
        }
    }
}

pub fn log_extension_trace(level: ExtensionTraceLevel, event: &str, details: &str) {
    match level {
        ExtensionTraceLevel::Debug => tracing::debug!(event, details, "extension event"),
        ExtensionTraceLevel::Info => tracing::info!(event, details, "extension event"),
        ExtensionTraceLevel::Warn => tracing::warn!(event, details, "extension event"),
    }
}

pub fn log_extension_version(extension_version: &ExtensionVersion) {
    let host_version = env!("CARGO_PKG_VERSION");
    match extension_version {
        ExtensionVersion::Reported(manifest_version) => tracing::info!(
            extension_version = manifest_version,
            host_version,
            "extension connected"
        ),
        ExtensionVersion::Unreported => tracing::warn!(
            host_version,
            "extension reports no version, it is older than this host and lacks features"
        ),
    }
}
