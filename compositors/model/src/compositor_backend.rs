use std::{
    collections::HashMap,
    fmt::{Debug, Display},
    path::Path,
    process,
};

use futures::{Stream, StreamExt, stream};

use crate::{
    compositor_ids::WindowId,
    compositor_output_facts::OutputInfo,
    compositor_requests::{CompositorRequest, CompositorRequestFailure},
    compositor_styling_model::{
        CompositorRulesRendering, EdgeShadowRendering, ModifierBindSupport, StylingControl,
    },
    compositor_window_state::CompositorUpdate,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorFeatureSupport {
    Available,
    Missing,
}

pub trait CompositorBackend: Clone + Debug + Send + Sync + 'static {
    fn display_name(&self) -> &'static str;

    fn session_variable(&self) -> &'static str;

    fn rules_file_name(&self) -> &'static str;

    fn include_snippet(&self) -> String;

    fn edge_shadow_rendering(&self) -> EdgeShadowRendering;

    #[must_use]
    fn notification_window_id(&self, hint_text: &str) -> Option<WindowId> {
        hint_text
            .trim()
            .parse()
            .inspect_err(|parse_failure| {
                tracing::debug!(?hint_text, error = %parse_failure, "notification window hint");
            })
            .ok()
    }

    fn overview_support(&self) -> CompositorFeatureSupport;

    fn window_thumbnail_support(&self) -> CompositorFeatureSupport;

    fn styling_support(&self, control: StylingControl) -> CompositorFeatureSupport;

    fn window_tagging_support(
        &self,
    ) -> impl Future<Output = CompositorFeatureSupport> + Send + use<Self>;

    fn compositor_updates(&self) -> impl Stream<Item = CompositorUpdate> + Send + use<Self>;

    fn compositor_version(&self) -> impl Future<Output = Option<String>> + Send + use<Self>;

    fn compositor_outputs(
        &self,
    ) -> impl Future<Output = Option<HashMap<String, OutputInfo>>> + Send + use<Self>;

    fn send_request(
        &self,
        request: CompositorRequest,
    ) -> impl Future<Output = Result<(), CompositorRequestFailure>> + Send + use<Self>;

    fn modifier_bind_support(&self)
    -> impl Future<Output = ModifierBindSupport> + Send + use<Self>;

    fn rendered_rules(&self, rendering: &CompositorRulesRendering) -> Result<String, String>;

    fn configured_workspace_names(
        &self,
        config_home: &Path,
    ) -> impl Future<Output = Option<Result<Vec<String>, String>>> + Send + use<Self>;
}

pub fn logged_query<Reply, Failure: Display>(
    query: &str,
    reply: Result<Reply, Failure>,
) -> Option<Reply> {
    reply
        .inspect_err(|query_failure| tracing::warn!(%query, error = %query_failure, "compositor"))
        .ok()
}

fn exit_without_compositor_events(compositor: &str, reason: &dyn Display) -> ! {
    tracing::error!(%compositor, %reason, "the bar cannot run without compositor events");
    process::exit(1)
}

pub fn followed_until_failure<Failure: Display>(
    compositor: &'static str,
    updates: impl Stream<Item = Result<CompositorUpdate, Failure>> + Send,
) -> impl Stream<Item = CompositorUpdate> + Send {
    updates
        .map(move |update| {
            update.unwrap_or_else(|follow_failure| {
                exit_without_compositor_events(compositor, &follow_failure)
            })
        })
        .chain(stream::poll_fn(move |_| {
            exit_without_compositor_events(compositor, &"the event stream ended")
        }))
}
