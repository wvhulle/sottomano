mod hyprland_dispatch_requests;
mod hyprland_lua_rules;
mod hyprland_lua_syntax;
mod hyprland_socket_connection;
mod hyprland_socket_events;
mod hyprland_workspace_identity;

use std::{collections::HashMap, future::ready, path::Path};

use futures::Stream;
use sottomano_compositor_model::{
    compositor_backend::{
        CompositorBackend, CompositorFeatureSupport, followed_until_failure, logged_query,
    },
    compositor_output_facts::OutputInfo,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
    compositor_styling_model::{
        CompositorStyling, EdgeShadowLook, EdgeShadowRendering, StylingControl, SwitchHeat,
    },
    compositor_window_state::CompositorUpdate,
    systemd_run_launches::launch_in_user_service,
};

use crate::{
    hyprland_dispatch_requests::{
        HyprlandDispatch, hyprland_command_accepted, referenced_workspace_key,
    },
    hyprland_lua_rules::hyprland_rule_calls,
    hyprland_socket_connection::HYPRLAND_SIGNATURE_ENV,
    hyprland_socket_events::{
        hyprland_compositor_updates, hyprland_outputs, hyprland_version, hyprland_window_pids,
        parsed_window_id,
    },
    hyprland_workspace_identity::hyprland_workspace_with_key,
};

pub struct HyprlandBackend;

impl CompositorBackend for HyprlandBackend {
    const DISPLAY_NAME: &'static str = "Hyprland";
    const FEATURE_NAME: &'static str = "hyprland";
    const SESSION_VARIABLE: &'static str = HYPRLAND_SIGNATURE_ENV;
    const RULES_FILE_NAME: &'static str = "hyprland.lua";
    const EDGE_SHADOW_RENDERING: EdgeShadowRendering = EdgeShadowRendering::SelfDrawnFalloff;

    fn notification_window_id(hint_text: &str) -> Option<u64> {
        parsed_window_id(hint_text.trim())
    }

    fn overview_support() -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn styling_support(_control: StylingControl) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn window_tagging_support() -> impl Future<Output = CompositorFeatureSupport> + Send {
        ready(CompositorFeatureSupport::Available)
    }

    fn compositor_updates() -> impl Stream<Item = CompositorUpdate> + Send {
        followed_until_failure(Self::DISPLAY_NAME, hyprland_compositor_updates())
    }

    async fn compositor_version() -> Option<String> {
        logged_query("version", hyprland_version().await).flatten()
    }

    async fn compositor_outputs() -> Option<HashMap<String, OutputInfo>> {
        logged_query("outputs", hyprland_outputs().await)
    }

    async fn compositor_window_pids() -> Option<Vec<i32>> {
        logged_query("windows", hyprland_window_pids().await)
    }

    async fn send_request(request: CompositorRequest) -> Result<(), CompositorRequestFailure> {
        let listed_workspace = match referenced_workspace_key(&request) {
            Some(workspace_key) => {
                hyprland_workspace_with_key(workspace_key)
                    .await
                    .map_err(|request_error| CompositorRequestFailure::Unreachable {
                        request: format!("{request:?}"),
                        reason: request_error.to_string(),
                    })?
            }
            None => None,
        };
        match HyprlandDispatch::new(&request, |_| listed_workspace.clone()) {
            HyprlandDispatch::Launch(command) => launch_in_user_service(&command).await,
            HyprlandDispatch::WorkspaceGone => Err(CompositorRequestFailure::WorkspaceGone {
                request: format!("{request:?}"),
            }),
            HyprlandDispatch::Unsupported => Err(CompositorRequestFailure::Unsupported {
                request: format!("{request:?}"),
                compositor: "Hyprland",
            }),
            HyprlandDispatch::Dispatcher(dispatcher) => {
                hyprland_command_accepted(format!("dispatch {dispatcher}")).await
            }
            HyprlandDispatch::Evaluation(statement_calls) => {
                let lua_statements: Vec<String> =
                    statement_calls.iter().map(ToString::to_string).collect();
                hyprland_command_accepted(format!("eval {}", lua_statements.join("; "))).await
            }
            HyprlandDispatch::Command(command) => {
                hyprland_command_accepted(command.to_owned()).await
            }
        }
    }

    fn rendered_rules(
        styling: CompositorStyling,
        switch_heat: &SwitchHeat,
        _edge_shadow_look: EdgeShadowLook,
    ) -> Result<String, String> {
        Ok(hyprland_rule_calls(styling, switch_heat)
            .iter()
            .map(|rule_call| rule_call.to_string() + "\n")
            .collect())
    }

    fn configured_workspace_names(
        _config_home: &Path,
    ) -> impl Future<Output = Option<Result<Vec<String>, String>>> + Send + use<> {
        async { None }
    }
}
