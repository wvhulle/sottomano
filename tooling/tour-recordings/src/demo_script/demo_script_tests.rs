use std::panic::{AssertUnwindSafe, catch_unwind};

use sottomano_widget_scenes::{
    scripted_session::{ColorMode, ScriptedSession},
    showcase_program::booting_clock,
};

use crate::demo_script::DEMOS;

#[test]
fn every_demo_script_reaches_each_target_on_screen() {
    let start = booting_clock();
    let unreachable_demos: Vec<&str> = DEMOS
        .iter()
        .filter(|demo| {
            catch_unwind(AssertUnwindSafe(|| {
                let mut session = ScriptedSession::start(demo.scene, start, ColorMode::Dark);
                session.rest();
                demo.script.iter().for_each(|step| session.perform(step));
            }))
            .is_err()
        })
        .map(|demo| demo.name)
        .collect();
    assert_eq!(unreachable_demos, Vec::<&str>::new());
}
