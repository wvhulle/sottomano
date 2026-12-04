use super::*;

fn candidates_with(compiled_in_features: &[&str]) -> Vec<CompositorSessionVariable> {
    COMPOSITOR_SESSION_VARIABLES
        .iter()
        .map(|candidate| CompositorSessionVariable {
            build_inclusion: if compiled_in_features.contains(&candidate.feature_name) {
                BuildInclusion::CompiledIn
            } else {
                BuildInclusion::CompiledOut
            },
            ..*candidate
        })
        .collect()
}

#[test]
fn a_compiled_out_session_names_the_missing_compositor() {
    let reason = missing_compositor_reason_among(&candidates_with(&["niri"]), |variable| {
        variable == "SWAYSOCK"
    });
    assert_eq!(
        reason,
        "a sway session is running (SWAYSOCK is set), but this build only includes niri; add \
         \"sway\" to services.sottomano.compositors or build with the sway cargo feature"
    );
}
