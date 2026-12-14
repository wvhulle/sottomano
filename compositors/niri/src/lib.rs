mod niri_action_requests;
mod niri_event_stream;
mod niri_kdl_config;
mod niri_kdl_rules;
mod niri_menu_hint_binds;
mod niri_output_facts;

use std::{collections::HashMap, future::ready, path::Path};

use futures::{Stream, StreamExt};
use niri_ipc::socket::SOCKET_PATH_ENV;
use sottomano_compositor_model::{
    compositor_backend::{CompositorBackend, CompositorFeatureSupport, logged_query},
    compositor_output_facts::OutputInfo,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
    compositor_styling_model::{
        CompositorRulesRendering, EdgeShadowRendering, ModifierBindSupport, StylingControl,
    },
    compositor_window_state::CompositorUpdate,
};
use tokio::task::spawn_blocking;

use crate::{
    niri_action_requests::{niri_window_tagging_support, send_niri_request},
    niri_event_stream::{LARGEST_EVENT_BATCH, NiriStreamProgress, niri_events},
    niri_kdl_config::configured_niri_workspace_names,
    niri_kdl_rules::SottomanoRules,
    niri_menu_hint_binds::{menu_hint_binds, niri_modifier_bind_support},
    niri_output_facts::{niri_outputs, niri_version},
};

#[derive(Debug, Clone, Copy)]
pub struct NiriBackend;

impl CompositorBackend for NiriBackend {
    fn display_name(&self) -> &'static str {
        "niri"
    }

    fn session_variable(&self) -> &'static str {
        SOCKET_PATH_ENV
    }

    fn rules_file_name(&self) -> &'static str {
        "niri.kdl"
    }

    fn include_snippet(&self) -> String {
        format!(
            r#"include optional=true "~/.config/sottomano/{rules_file_name}"
"#,
            rules_file_name = self.rules_file_name()
        )
    }

    fn edge_shadow_rendering(&self) -> EdgeShadowRendering {
        EdgeShadowRendering::CompositorShadow
    }

    fn overview_support(&self) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn window_thumbnail_support(&self) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn styling_support(&self, _control: StylingControl) -> CompositorFeatureSupport {
        CompositorFeatureSupport::Available
    }

    fn window_tagging_support(
        &self,
    ) -> impl Future<Output = CompositorFeatureSupport> + Send + use<> {
        async {
            spawn_blocking(niri_window_tagging_support)
                .await
                .unwrap_or_else(|join_failure| {
                    tracing::warn!(error = %join_failure, "niri window tagging probe did not finish");
                    CompositorFeatureSupport::Missing
                })
        }
    }

    fn compositor_updates(&self) -> impl Stream<Item = CompositorUpdate> + Send + use<> {
        niri_events()
            .ready_chunks(LARGEST_EVENT_BATCH)
            .scan(NiriStreamProgress::default(), |progress, events| {
                ready(Some(progress.applied(events)))
            })
            .filter_map(ready)
    }

    fn compositor_version(&self) -> impl Future<Output = Option<String>> + Send + use<> {
        async {
            logged_query(
                "version",
                spawn_blocking(niri_version)
                    .await
                    .unwrap_or_else(|join_failure| Err(join_failure.into())),
            )
        }
    }

    fn compositor_outputs(
        &self,
    ) -> impl Future<Output = Option<HashMap<String, OutputInfo>>> + Send + use<> {
        async {
            logged_query(
                "outputs",
                spawn_blocking(niri_outputs)
                    .await
                    .unwrap_or_else(|join_failure| Err(join_failure.into())),
            )
        }
    }

    fn send_request(
        &self,
        request: CompositorRequest,
    ) -> impl Future<Output = Result<(), CompositorRequestFailure>> + Send + use<> {
        async move {
            let request_text = format!("{request:?}");
            spawn_blocking(move || send_niri_request(&request))
                .await
                .unwrap_or_else(|join_error| {
                    Err(CompositorRequestFailure::Unreachable {
                        request: request_text,
                        reason: join_error.to_string(),
                    })
                })
        }
    }

    fn modifier_bind_support(&self) -> impl Future<Output = ModifierBindSupport> + Send + use<> {
        niri_modifier_bind_support()
    }

    fn rendered_rules(&self, rendering: &CompositorRulesRendering) -> Result<String, String> {
        let styling_rules = SottomanoRules::styled(
            rendering.styling,
            &rendering.switch_heat,
            rendering.edge_shadow_look,
        )
        .to_kdl_v1()
        .map_err(|render_error| render_error.to_string())?;
        Ok(styling_rules
            + &menu_hint_binds(
                rendering.modifier_bind_support,
                rendering.hint_trigger,
                &rendering.control_program,
            ))
    }

    fn configured_workspace_names(
        &self,
        config_home: &Path,
    ) -> impl Future<Output = Option<Result<Vec<String>, String>>> + Send + use<> {
        let configured_names = configured_niri_workspace_names(config_home);
        async move { Some(configured_names.await) }
    }
}
