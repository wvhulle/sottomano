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
    compositor_ids::WindowId,
    compositor_output_facts::OutputInfo,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
    compositor_styling_model::{
        CompositorRulesRendering, EdgeShadowRendering, ModifierBindSupport, StylingControl,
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
        hyprland_compositor_updates, hyprland_outputs, hyprland_version, parsed_window_id,
    },
    hyprland_workspace_identity::hyprland_workspace_with_key,
};

#[derive(Debug, Clone, Copy)]
pub struct HyprlandBackend;

impl CompositorBackend for HyprlandBackend {
    fn display_name(&self) -> &'static str {
        "Hyprland"
    }

    fn session_variable(&self) -> &'static str {
        HYPRLAND_SIGNATURE_ENV
    }

    fn rules_file_name(&self) -> &'static str {
        "hyprland.lua"
    }

    fn include_snippet(&self) -> String {
        format!(
            r#"local sottomano_config_home = os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")
local sottomano_rules_path = sottomano_config_home .. "/sottomano/{rules_file_name}"
local sottomano_rules_file = io.open(sottomano_rules_path)
if sottomano_rules_file then
  sottomano_rules_file:close()
  dofile(sottomano_rules_path)
end
"#,
            rules_file_name = self.rules_file_name()
        )
    }

    fn edge_shadow_rendering(&self) -> EdgeShadowRendering {
        EdgeShadowRendering::SelfDrawnFalloff
    }

    fn notification_window_id(&self, hint_text: &str) -> Option<WindowId> {
        parsed_window_id(hint_text.trim())
    }

    fn overview_support(&self) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn window_thumbnail_support(&self) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Missing
    }

    fn styling_support(&self, _control: StylingControl) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn window_tagging_support(
        &self,
    ) -> impl Future<Output = CompositorFeatureSupport> + Send + use<> {
        ready(CompositorFeatureSupport::Available)
    }

    fn compositor_updates(&self) -> impl Stream<Item = CompositorUpdate> + Send + use<> {
        followed_until_failure(self.display_name(), hyprland_compositor_updates())
    }

    fn compositor_version(&self) -> impl Future<Output = Option<String>> + Send + use<> {
        async { logged_query("version", hyprland_version().await).flatten() }
    }

    fn compositor_outputs(
        &self,
    ) -> impl Future<Output = Option<HashMap<String, OutputInfo>>> + Send + use<> {
        async { logged_query("outputs", hyprland_outputs().await) }
    }

    fn send_request(
        &self,
        request: CompositorRequest,
    ) -> impl Future<Output = Result<(), CompositorRequestFailure>> + Send + use<> {
        async move {
            let listed_workspace =
                match referenced_workspace_key(&request) {
                    Some(workspace_key) => hyprland_workspace_with_key(workspace_key)
                        .await
                        .map_err(|request_error| CompositorRequestFailure::Unreachable {
                            request: format!("{request:?}"),
                            reason: request_error.to_string(),
                        })?,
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
    }

    fn modifier_bind_support(&self) -> impl Future<Output = ModifierBindSupport> + Send + use<> {
        ready(ModifierBindSupport::ChordOnly)
    }

    fn rendered_rules(&self, rendering: &CompositorRulesRendering) -> Result<String, String> {
        Ok(
            hyprland_rule_calls(rendering.styling, &rendering.switch_heat)
                .iter()
                .map(|rule_call| rule_call.to_string() + "\n")
                .collect(),
        )
    }

    fn configured_workspace_names(
        &self,
        _config_home: &Path,
    ) -> impl Future<Output = Option<Result<Vec<String>, String>>> + Send + use<> {
        ready(None)
    }
}
