use std::{
    env::temp_dir,
    path::{Path, PathBuf},
    process,
};

use sottomano_compositor_model::compositor_styling_model::{
    MENU_HINTS_HIDE, MENU_HINTS_SHOW, MenuHintBind,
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
pub(crate) fn menu_hint_binds(menu_hint_bind: MenuHintBind, control_program: &Path) -> String {
    let bind = match menu_hint_bind {
        MenuHintBind::ModifierHold => format!(
            "    Mod+Ctrl {{\n        press {{ {} }}\n        release {{ {} }}\n    }}\n",
            spawn_action(control_program, MENU_HINTS_SHOW),
            spawn_action(control_program, MENU_HINTS_HIDE)
        ),
        MenuHintBind::ChordPress => {
            format!(
                "    Mod+Ctrl+Space {{ {} }}\n",
                spawn_action(control_program, MENU_HINTS_SHOW)
            )
        }
    };
    format!("binds {{\n{bind}}}\n")
}

pub(crate) async fn niri_menu_hint_bind() -> MenuHintBind {
    let probe_path = temp_dir().join(format!(
        "sottomano-modifier-hold-probe-{}.kdl",
        process::id()
    ));
    if let Err(write_error) = fs::write(
        &probe_path,
        menu_hint_binds(MenuHintBind::ModifierHold, &PathBuf::from("true")),
    )
    .await
    {
        tracing::warn!(error = %write_error, path = %probe_path.display(), "could not write the niri bind probe");
        return MenuHintBind::ChordPress;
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
        Ok(output) if output.status.success() => MenuHintBind::ModifierHold,
        Ok(_) => {
            tracing::info!(
                "niri has no modifier-only press and release binds; menu hints open with \
                 Super+Ctrl+Space"
            );
            MenuHintBind::ChordPress
        }
        Err(spawn_error) => {
            tracing::warn!(error = %spawn_error, "could not run niri validate");
            MenuHintBind::ChordPress
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTROL_PROGRAM: &str = "/run/sottomanoctl";

    #[test]
    fn modifier_hold_shows_on_press_and_hides_on_release() {
        assert_eq!(
            menu_hint_binds(MenuHintBind::ModifierHold, Path::new(CONTROL_PROGRAM)),
            "binds {\n    Mod+Ctrl {\n        press { spawn \"/run/sottomanoctl\" \"menus\" \
             \"hints\" \"show\"; }\n        release { spawn \"/run/sottomanoctl\" \"menus\" \
             \"hints\" \"hide\"; }\n    }\n}\n"
        );
    }

    #[test]
    fn chord_press_shows_on_super_ctrl_space() {
        assert_eq!(
            menu_hint_binds(MenuHintBind::ChordPress, Path::new(CONTROL_PROGRAM)),
            "binds {\n    Mod+Ctrl+Space { spawn \"/run/sottomanoctl\" \"menus\" \"hints\" \
             \"show\"; }\n}\n"
        );
    }
}
