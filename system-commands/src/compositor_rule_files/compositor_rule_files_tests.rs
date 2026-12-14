use std::{
    io,
    path::{Path, PathBuf},
};

use sottomano_compositor_model::{
    compositor_backend::CompositorFeatureSupport,
    compositor_styling_model::{
        AppWindowLayout, CompositorStyling, CompositorStylingFacts, MenuHintTrigger,
        ShellBlurDepth, StylingControlSupport,
    },
};

use super::{CompositorRulesFile, RulesSaveError, SaveStep};

fn styled() -> CompositorStyling {
    CompositorStyling {
        blur_depth: ShellBlurDepth::WallpaperOnly,
        layout: AppWindowLayout {
            window_corner_radius_px: 7.5,
            gaps_px: 5.0,
        },
    }
}

fn styled_compositor_facts() -> CompositorStylingFacts {
    CompositorStylingFacts {
        display_name: "niri",
        rules_file_name: "niri.kdl",
        control_support: StylingControlSupport {
            window_corner_radius: CompositorFeatureSupport::Available,
            window_gaps: CompositorFeatureSupport::Available,
            shell_blur_depth: CompositorFeatureSupport::Available,
            switch_heat_borders: CompositorFeatureSupport::Available,
        },
    }
}

fn rendered_by_shell(
    rules: &mut CompositorRulesFile,
    requested: Result<SaveStep, RulesSaveError>,
) -> SaveStep {
    match requested.unwrap() {
        SaveStep::Render(rendering) => rules.adopt_rendered(Ok(format!("{rendering:?}"))).unwrap(),
        other_step => other_step,
    }
}

fn rules_file_after_first_write() -> CompositorRulesFile {
    let mut rules = CompositorRulesFile::new(
        Path::new("/nonexistent"),
        styled_compositor_facts(),
        PathBuf::from("/nonexistent/sottomanoctl"),
    );
    let loaded = rules.styling_loaded(CompositorStyling::default());
    rendered_by_shell(&mut rules, loaded);
    rules.finish_write(Ok(()));
    rules
}

#[test]
fn a_failed_write_is_reported_and_retried_by_an_identical_save() {
    let mut rules = rules_file_after_first_write();
    let first_save = rules.save(styled());
    assert!(matches!(
        rendered_by_shell(&mut rules, first_save),
        SaveStep::StartWrite(_)
    ));
    assert!(matches!(
        rules.finish_write(Err(io::ErrorKind::PermissionDenied)),
        SaveStep::NothingInFlight
    ));
    assert_eq!(
        rules.unwritable().map(|unwritable| unwritable.kind),
        Some(io::ErrorKind::PermissionDenied)
    );
    let retried_save = rules.save(styled());
    assert!(matches!(
        rendered_by_shell(&mut rules, retried_save),
        SaveStep::StartWrite(_)
    ));
}

#[test]
fn a_changed_hint_trigger_renders_the_rules_again() {
    let mut rules = rules_file_after_first_write();
    let Ok(SaveStep::Render(rendering)) = rules.adopt_hint_trigger(styled(), MenuHintTrigger::Tap)
    else {
        panic!("a new hint trigger asks the shell to render the rules");
    };
    assert_eq!(rendering.hint_trigger, MenuHintTrigger::Tap);
}

#[test]
fn an_unchanged_hint_trigger_renders_nothing() {
    let mut rules = rules_file_after_first_write();
    assert!(matches!(
        rules.adopt_hint_trigger(styled(), MenuHintTrigger::Hold),
        Ok(SaveStep::NothingInFlight)
    ));
}
