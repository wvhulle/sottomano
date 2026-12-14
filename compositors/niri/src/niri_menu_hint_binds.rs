use std::{
    env::temp_dir,
    path::{Path, PathBuf},
    process,
};

use sottomano_compositor_model::compositor_styling_model::{
    MENU_HINTS_HIDE, MENU_HINTS_SHOW, MenuHintTrigger, ModifierBindSupport,
};
use tokio::{fs, process::Command};

fn spawn_action(control_program: &Path, arguments: [&str; 3]) -> String {
    let quoted_arguments: Vec<String> = arguments
        .iter()
        .map(|argument| format!("\"{argument}\""))
        .collect();
    format!(
        "spawn \"{}\" {};",
        control_program.display(),
        quoted_arguments.join(" ")
    )
}

#[must_use]
pub(crate) fn menu_hint_binds(
    modifier_bind_support: ModifierBindSupport,
    hint_trigger: MenuHintTrigger,
    control_program: &Path,
) -> String {
    let show = spawn_action(control_program, MENU_HINTS_SHOW);
    let bind = match (modifier_bind_support, hint_trigger) {
        (ModifierBindSupport::PressAndRelease, MenuHintTrigger::Hold) => format!(
            "    Mod+Ctrl {{\n        press {{ {show} }}\n        release {{ {} }}\n    }}\n",
            spawn_action(control_program, MENU_HINTS_HIDE)
        ),
        (ModifierBindSupport::PressAndRelease, MenuHintTrigger::Tap) => {
            format!("    Mod+Ctrl {{\n        release {{ {show} }}\n    }}\n")
        }
        (ModifierBindSupport::ChordOnly, MenuHintTrigger::Hold | MenuHintTrigger::Tap) => {
            format!("    Mod+Ctrl+Space {{ {show} }}\n")
        }
    };
    format!("binds {{\n{bind}}}\n")
}

pub(crate) async fn niri_modifier_bind_support() -> ModifierBindSupport {
    let probe_path = temp_dir().join(format!(
        "sottomano-modifier-hold-probe-{}.kdl",
        process::id()
    ));
    if let Err(write_error) = fs::write(
        &probe_path,
        menu_hint_binds(
            ModifierBindSupport::PressAndRelease,
            MenuHintTrigger::Hold,
            &PathBuf::from("true"),
        ),
    )
    .await
    {
        tracing::warn!(error = %write_error, path = %probe_path.display(), "could not write the niri bind probe");
        return ModifierBindSupport::ChordOnly;
    }
    let validation = Command::new("niri")
        .arg("validate")
        .arg("--config")
        .arg(&probe_path)
        .output()
        .await;
    if let Err(remove_error) = fs::remove_file(&probe_path).await {
        tracing::warn!(error = %remove_error, path = %probe_path.display(), "could not remove the niri bind probe");
    }
    match validation {
        Ok(output) if output.status.success() => ModifierBindSupport::PressAndRelease,
        Ok(_) => {
            tracing::info!(
                "niri has no modifier-only press and release binds; menu hints open with \
                 Super+Ctrl+Space"
            );
            ModifierBindSupport::ChordOnly
        }
        Err(spawn_error) => {
            tracing::warn!(error = %spawn_error, "could not run niri validate");
            ModifierBindSupport::ChordOnly
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL_PROGRAM: &str = "/run/sottomanoctl";

    fn rendered(support: ModifierBindSupport, trigger: MenuHintTrigger) -> String {
        menu_hint_binds(support, trigger, Path::new(CONTROL_PROGRAM))
    }

    #[test]
    fn hold_shows_on_press_and_hides_on_release() {
        assert_eq!(
            rendered(ModifierBindSupport::PressAndRelease, MenuHintTrigger::Hold),
            "binds {\n    Mod+Ctrl {\n        press { spawn \"/run/sottomanoctl\" \"menus\" \
             \"hints\" \"show\"; }\n        release { spawn \"/run/sottomanoctl\" \"menus\" \
             \"hints\" \"hide\"; }\n    }\n}\n"
        );
    }

    #[test]
    fn tap_shows_on_a_clean_release() {
        assert_eq!(
            rendered(ModifierBindSupport::PressAndRelease, MenuHintTrigger::Tap),
            "binds {\n    Mod+Ctrl {\n        release { spawn \"/run/sottomanoctl\" \"menus\" \
             \"hints\" \"show\"; }\n    }\n}\n"
        );
    }

    #[test]
    fn chord_only_shows_on_super_ctrl_space_for_either_trigger() {
        let chord = "binds {\n    Mod+Ctrl+Space { spawn \"/run/sottomanoctl\" \"menus\" \
                     \"hints\" \"show\"; }\n}\n";
        assert_eq!(
            rendered(ModifierBindSupport::ChordOnly, MenuHintTrigger::Hold),
            chord
        );
        assert_eq!(
            rendered(ModifierBindSupport::ChordOnly, MenuHintTrigger::Tap),
            chord
        );
    }
}
