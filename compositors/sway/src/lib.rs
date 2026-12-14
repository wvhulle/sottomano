mod sway_command_requests;
mod sway_ipc_connection;
mod sway_ipc_events;

use std::{collections::HashMap, future::ready, path::Path};

use futures::Stream;
use sottomano_compositor_model::{
    compositor_backend::{
        CompositorBackend, CompositorFeatureSupport, followed_until_failure, logged_query,
    },
    compositor_output_facts::OutputInfo,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
    compositor_styling_model::{
        CompositorRulesRendering, EdgeShadowRendering, MENU_HINTS_SHOW, ModifierBindSupport,
        StylingControl,
    },
    compositor_window_state::CompositorUpdate,
    systemd_run_launches::launch_in_user_service,
};
use swayipc_types::{CommandOutcome, CommandType};

use crate::{
    sway_command_requests::{SwayCommand, referenced_workspace, sway_workspace_name},
    sway_ipc_connection::{SWAY_SOCKET_ENV, SwayIpcConnection},
    sway_ipc_events::{sway_compositor_updates, sway_outputs, sway_version},
};

#[derive(Debug, Clone, Copy)]
pub struct SwayBackend;

impl CompositorBackend for SwayBackend {
    fn display_name(&self) -> &'static str {
        "sway"
    }

    fn session_variable(&self) -> &'static str {
        SWAY_SOCKET_ENV
    }

    fn rules_file_name(&self) -> &'static str {
        "sway.conf"
    }

    fn include_snippet(&self) -> String {
        format!(
            r"include ${{XDG_CONFIG_HOME:-$HOME/.config}}/sottomano/{rules_file_name}
",
            rules_file_name = self.rules_file_name()
        )
    }

    fn edge_shadow_rendering(&self) -> EdgeShadowRendering {
        EdgeShadowRendering::SelfDrawnFalloff
    }

    fn overview_support(&self) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Missing
    }

    fn window_thumbnail_support(&self) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Missing
    }

    fn styling_support(&self, control: StylingControl) -> CompositorFeatureSupport {
        match control {
            StylingControl::WindowCornerRadius
            | StylingControl::ShellBlurDepth
            | StylingControl::SwitchHeatBorders => CompositorFeatureSupport::Missing,
            StylingControl::WindowGaps => CompositorFeatureSupport::Available,
        }
    }

    fn window_tagging_support(
        &self,
    ) -> impl Future<Output = CompositorFeatureSupport> + Send + use<> {
        ready(CompositorFeatureSupport::Missing)
    }

    fn compositor_updates(&self) -> impl Stream<Item = CompositorUpdate> + Send + use<> {
        followed_until_failure(self.display_name(), sway_compositor_updates())
    }

    fn compositor_version(&self) -> impl Future<Output = Option<String>> + Send + use<> {
        async { logged_query("version", sway_version().await) }
    }

    fn compositor_outputs(
        &self,
    ) -> impl Future<Output = Option<HashMap<String, OutputInfo>>> + Send + use<> {
        async { logged_query("outputs", sway_outputs().await) }
    }

    fn send_request(
        &self,
        request: CompositorRequest,
    ) -> impl Future<Output = Result<(), CompositorRequestFailure>> + Send + use<> {
        async move {
            let unreachable = |reason: String| CompositorRequestFailure::Unreachable {
                request: format!("{request:?}"),
                reason,
            };
            let mut connection = SwayIpcConnection::connect()
                .await
                .map_err(|connect_error| unreachable(connect_error.to_string()))?;
            let workspace_name = match referenced_workspace(&request) {
                Some(workspace) => sway_workspace_name(&mut connection, workspace)
                    .await
                    .map_err(|request_error| unreachable(request_error.to_string()))?,
                None => None,
            };
            match SwayCommand::new(&request, |_| workspace_name.clone()) {
                SwayCommand::Launch(command) => launch_in_user_service(&command).await,
                SwayCommand::Unsupported => Err(CompositorRequestFailure::Unsupported {
                    request: format!("{request:?}"),
                    compositor: "sway",
                }),
                SwayCommand::Text(command) => {
                    let outcomes: Vec<CommandOutcome> = connection
                        .request(CommandType::RunCommand, &command)
                        .await
                        .map_err(|request_error| unreachable(request_error.to_string()))?;
                    outcomes
                        .into_iter()
                        .try_for_each(CommandOutcome::decode)
                        .map_err(|refusal| CompositorRequestFailure::Rejected {
                            request: command,
                            reason: refusal.to_string(),
                        })
                }
            }
        }
    }

    fn modifier_bind_support(&self) -> impl Future<Output = ModifierBindSupport> + Send + use<> {
        ready(ModifierBindSupport::ChordOnly)
    }

    fn rendered_rules(&self, rendering: &CompositorRulesRendering) -> Result<String, String> {
        Ok(format!(
            "gaps inner {}\nbindsym Mod4+Ctrl+space exec {} {}\n",
            rendering.styling.layout.gaps_px.round(),
            rendering.control_program.display(),
            MENU_HINTS_SHOW.join(" ")
        ))
    }

    fn configured_workspace_names(
        &self,
        _config_home: &Path,
    ) -> impl Future<Output = Option<Result<Vec<String>, String>>> + Send + use<> {
        ready(None)
    }
}
