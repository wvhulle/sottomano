use std::{
    env,
    fmt::{self, Display, Formatter},
};

use sottomano_compositor_model::compositor_backend::CompositorBackend;
#[cfg(feature = "hyprland")]
use sottomano_hyprland::HyprlandBackend;
#[cfg(feature = "niri")]
use sottomano_niri::NiriBackend;
#[cfg(feature = "sway")]
use sottomano_sway::SwayBackend;

pub trait CompositorBackendConsumer {
    type Outcome;

    fn consume_backend<Backend: CompositorBackend>(self, backend: Backend) -> Self::Outcome;
}

pub fn consumed_running_compositor<Consumer: CompositorBackendConsumer>(
    consumer: Consumer,
) -> Result<Consumer::Outcome, MissingCompositor> {
    match consumed_backend_where(consumer, |identity| {
        env::var_os(identity.session_variable).is_some()
    }) {
        Ok(outcome) => Ok(outcome),
        Err(_unconsumed) => Err(missing_compositor_among(
            &COMPOSITOR_SESSION_VARIABLES,
            |session_variable| env::var_os(session_variable).is_some(),
        )),
    }
}

pub fn consumed_compiled_in_compositor<Consumer: CompositorBackendConsumer>(
    display_name: &str,
    consumer: Consumer,
) -> Option<Consumer::Outcome> {
    let Ok(outcome) = consumed_backend_where(consumer, |identity| {
        identity.display_name.eq_ignore_ascii_case(display_name)
    }) else {
        return None;
    };
    Some(outcome)
}

#[derive(Debug, Clone, Copy)]
struct BackendIdentity {
    display_name: &'static str,
    session_variable: &'static str,
}

impl<Backend: CompositorBackend> From<&Backend> for BackendIdentity {
    fn from(backend: &Backend) -> Self {
        Self {
            display_name: backend.display_name(),
            session_variable: backend.session_variable(),
        }
    }
}

fn consumed_backend_where<Consumer: CompositorBackendConsumer>(
    consumer: Consumer,
    selects_backend: impl Fn(BackendIdentity) -> bool,
) -> Result<Consumer::Outcome, Consumer> {
    #[cfg(feature = "niri")]
    if selects_backend(BackendIdentity::from(&NiriBackend)) {
        return Ok(consumer.consume_backend(NiriBackend));
    }
    #[cfg(feature = "hyprland")]
    if selects_backend(BackendIdentity::from(&HyprlandBackend)) {
        return Ok(consumer.consume_backend(HyprlandBackend));
    }
    #[cfg(feature = "sway")]
    if selects_backend(BackendIdentity::from(&SwayBackend)) {
        return Ok(consumer.consume_backend(SwayBackend));
    }
    Err(consumer)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissingCompositor {
    CompiledOut {
        display_name: &'static str,
        session_variable: &'static str,
        feature_name: &'static str,
        included_names: Vec<&'static str>,
    },
    NoSession {
        unset_variables: Vec<&'static str>,
    },
}

impl Display for MissingCompositor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CompiledOut {
                display_name,
                session_variable,
                feature_name,
                included_names,
            } => write!(
                formatter,
                "a {display_name} session is running ({session_variable} is set), but this build \
                 only includes {}; build it with the {feature_name} cargo feature",
                included_names.join(", "),
            ),
            Self::NoSession { unset_variables } => write!(
                formatter,
                "no supported compositor session was found: {} is unset",
                unset_variables.join(", ")
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CompositorSessionVariable {
    display_name: &'static str,
    feature_name: &'static str,
    session_variable: &'static str,
    build_inclusion: BuildInclusion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BuildInclusion {
    CompiledIn,
    CompiledOut,
}

const COMPOSITOR_SESSION_VARIABLES: [CompositorSessionVariable; 3] = [
    CompositorSessionVariable {
        display_name: "niri",
        feature_name: "niri",
        session_variable: "NIRI_SOCKET",
        build_inclusion: if cfg!(feature = "niri") {
            BuildInclusion::CompiledIn
        } else {
            BuildInclusion::CompiledOut
        },
    },
    CompositorSessionVariable {
        display_name: "sway",
        feature_name: "sway",
        session_variable: "SWAYSOCK",
        build_inclusion: if cfg!(feature = "sway") {
            BuildInclusion::CompiledIn
        } else {
            BuildInclusion::CompiledOut
        },
    },
    CompositorSessionVariable {
        display_name: "Hyprland",
        feature_name: "hyprland",
        session_variable: "HYPRLAND_INSTANCE_SIGNATURE",
        build_inclusion: if cfg!(feature = "hyprland") {
            BuildInclusion::CompiledIn
        } else {
            BuildInclusion::CompiledOut
        },
    },
];

fn missing_compositor_among(
    candidates: &[CompositorSessionVariable],
    session_variable_is_set: impl Fn(&str) -> bool,
) -> MissingCompositor {
    let compiled_in = candidates
        .iter()
        .filter(|candidate| candidate.build_inclusion == BuildInclusion::CompiledIn);
    let running_but_compiled_out = candidates.iter().find(|candidate| {
        candidate.build_inclusion == BuildInclusion::CompiledOut
            && session_variable_is_set(candidate.session_variable)
    });
    if let Some(compiled_out) = running_but_compiled_out {
        return MissingCompositor::CompiledOut {
            display_name: compiled_out.display_name,
            session_variable: compiled_out.session_variable,
            feature_name: compiled_out.feature_name,
            included_names: compiled_in
                .map(|candidate| candidate.display_name)
                .collect(),
        };
    }
    MissingCompositor::NoSession {
        unset_variables: compiled_in
            .map(|candidate| candidate.session_variable)
            .collect(),
    }
}

#[cfg(test)]
mod compositor_connection_tests;
