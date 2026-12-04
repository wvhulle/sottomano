use std::{io, path::Path};

use sottomano_compositor_model::compositor_styling_model::{
    AppWindowLayout, CompositorStyling, ShellBlurDepth,
};
use sottomano_compositors::compositor_connection::CompositorKind;

use super::{CompositorRulesFile, SaveStep};

fn styled() -> CompositorStyling {
    CompositorStyling {
        blur_depth: ShellBlurDepth::WallpaperOnly,
        layout: AppWindowLayout {
            window_corner_radius_px: 7.5,
            gaps_px: 5.0,
        },
    }
}

fn compiled_in_compositor() -> CompositorKind {
    *CompositorKind::COMPILED_IN
        .first()
        .expect("the tests build with at least one compositor")
}

fn compiled_in_rules_file() -> CompositorRulesFile {
    CompositorRulesFile::in_config_home(Path::new("/nonexistent"), Some(compiled_in_compositor()))
}

fn rules_file_after_first_write() -> CompositorRulesFile {
    let mut rules = compiled_in_rules_file();
    let _ = rules.styling_loaded(CompositorStyling::default());
    rules.finish_write(Ok(()));
    rules
}

#[test]
fn a_failed_write_is_reported_and_retried_by_an_identical_save() {
    let mut rules = rules_file_after_first_write();
    assert!(matches!(rules.save(styled()), Ok(SaveStep::StartWrite(_))));
    assert!(matches!(
        rules.finish_write(Err(io::ErrorKind::PermissionDenied)),
        SaveStep::NothingInFlight
    ));
    assert_eq!(
        rules.unwritable().map(|unwritable| unwritable.kind),
        Some(io::ErrorKind::PermissionDenied)
    );
    assert!(matches!(rules.save(styled()), Ok(SaveStep::StartWrite(_))));
}
