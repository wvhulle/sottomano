const CMD_ICONS: &[(&str, &str)] = &[
    ("nvim", "nvim"),
    ("neovim", "nvim"),
    ("vim", "vim"),
    ("hx", "helix"),
    ("helix", "helix"),
    ("emacs", "emacs"),
    ("nano", "text-editor"),
    ("micro", "text-editor"),
    ("code", "visual-studio-code"),
    ("codium", "visual-studio-code"),
    ("zed", "text-editor"),
    ("git", "git"),
    ("jj", "gitg"),
    ("jjj", "gitg"),
    ("jjui", "gitg"),
    ("lazygit", "git-cola"),
    ("lg", "git-cola"),
    ("gitui", "git-cola"),
    ("tig", "git-cola"),
    ("convco", "git"),
    ("onefetch", "git"),
    ("rad", "git"),
    ("pre-commit", "git"),
    ("gh", "github-desktop"),
    ("glab", "github-desktop"),
    ("fj", "github-desktop"),
    ("claude", "claude"),
    ("opencode", "copilot"),
    ("aider", "copilot"),
    ("ollama", "ollama"),
    ("cargo", "applications-development"),
    ("rustc", "applications-development"),
    ("rustup", "applications-development"),
    ("rust-analyzer", "applications-development"),
    ("bacon", "applications-development"),
    ("clippy", "applications-development"),
    ("nix", "nix-snowflake"),
    ("nh", "nix-snowflake"),
    ("nom", "nix-snowflake"),
    ("nix-shell", "nix-snowflake"),
    ("nix-build", "nix-snowflake"),
    ("nix-store", "nix-snowflake"),
    ("nix-tree", "nix-snowflake"),
    ("nix-locate", "nix-snowflake"),
    ("nix-prefetch-github", "nix-snowflake"),
    ("nixos-rebuild", "nix-snowflake"),
    ("home-manager", "nix-snowflake"),
    ("home-switch", "nix-snowflake"),
    ("system-switch", "nix-snowflake"),
    ("statix", "nix-snowflake"),
    ("deadnix", "nix-snowflake"),
    ("nixfmt", "nix-snowflake"),
    ("agenix", "nix-snowflake"),
    ("python", "python"),
    ("python3", "python"),
    ("ipython", "python"),
    ("uv", "python"),
    ("pip", "python"),
    ("pipx", "python"),
    ("ruff", "python"),
    ("node", "applications-development"),
    ("npm", "applications-development"),
    ("npx", "applications-development"),
    ("pnpm", "applications-development"),
    ("yarn", "applications-development"),
    ("bun", "applications-development"),
    ("deno", "applications-development"),
    ("go", "applications-development"),
    ("make", "applications-development"),
    ("cmake", "applications-development"),
    ("ninja", "applications-development"),
    ("conan", "package-x-generic"),
    ("typst", "latex"),
    ("tectonic", "latex"),
    ("latexmk", "latex"),
    ("pdflatex", "latex"),
    ("tree-sitter", "applications-development"),
    ("treefmt", "applications-development"),
    ("tokei", "applications-development"),
    ("docker", "docker"),
    ("docker-compose", "docker"),
    ("lazydocker", "docker"),
    ("podman", "ui-container-podman-symbolic"),
    ("k9s", "container-terminal-symbolic"),
    ("kubectl", "container-terminal-symbolic"),
    ("helm", "container-terminal-symbolic"),
    ("sudo", "security-high"),
    ("doas", "security-high"),
    ("systemctl", "applications-system"),
    ("systemd-analyze", "applications-system"),
    ("loginctl", "applications-system"),
    ("journalctl", "logviewer"),
    ("dmesg", "logviewer"),
    ("reboot", "system-reboot"),
    ("poweroff", "system-shutdown"),
    ("shutdown", "system-shutdown"),
    ("nmcli", "network-manager"),
    ("nmtui", "network-manager"),
    ("mmcli", "modem"),
    ("bluetoothctl", "preferences-system-bluetooth"),
    ("powerprofilesctl", "preferences-system-power"),
    ("brightnessctl", "display-brightness"),
    ("solar-brightness", "display-brightness"),
    ("darkman", "display-brightness"),
    ("niri", "preferences-desktop-display"),
    ("playerctl", "multimedia-player"),
    ("spotify_player", "multimedia-player"),
    ("ncmpcpp", "multimedia-player"),
    ("mpv", "multimedia-player"),
    ("pactl", "audio-volume-high"),
    ("wpctl", "audio-volume-high"),
    ("alsamixer", "audio-volume-high"),
    ("pavucontrol", "audio-volume-high"),
    ("tailscale", "network-vpn"),
    ("wg", "network-vpn"),
    ("wg-quick", "network-vpn"),
    ("ssh", "gnome-fs-ssh"),
    ("scp", "gnome-fs-ssh"),
    ("sftp", "gnome-fs-ssh"),
    ("rsync", "gnome-fs-ssh"),
    ("ssh-add", "gnome-fs-ssh"),
    ("ssh-keygen", "gnome-fs-ssh"),
    ("curl", "applications-internet"),
    ("wget", "applications-internet"),
    ("xh", "applications-internet"),
    ("xdg-open", "web-browser"),
    ("ping", "network-wired"),
    ("traceroute", "network-wired"),
    ("dig", "network-wired"),
    ("gpg", "gnupg"),
    ("pass", "password-manager"),
    ("notify-send", "dialog-information"),
    ("watch", "clock"),
    ("man", "system-help"),
    ("tldr", "system-help"),
    ("jira", "applications-office"),
    ("jiratui", "applications-office"),
    ("htop", "htop"),
    ("top", "htop"),
    ("btop", "btop"),
    ("btm", "btop"),
    ("bpytop", "btop"),
    ("ps", "utilities-system-monitor"),
    ("dust", "disk-usage-analyzer"),
    ("ncdu", "disk-usage-analyzer"),
    ("du", "disk-usage-analyzer"),
    ("df", "disk-usage-analyzer"),
    ("duf", "disk-usage-analyzer"),
    ("lsblk", "drive-harddisk"),
    ("fdisk", "drive-harddisk"),
    ("gparted", "drive-harddisk"),
    ("ranger", "system-file-manager"),
    ("yazi", "system-file-manager"),
    ("lf", "system-file-manager"),
    ("nnn", "system-file-manager"),
    ("broot", "system-file-manager"),
    ("tree", "system-file-manager"),
    ("eza", "system-file-manager"),
    ("lsd", "system-file-manager"),
    ("tar", "utilities-file-archiver"),
    ("zip", "utilities-file-archiver"),
    ("unzip", "utilities-file-archiver"),
    ("7z", "utilities-file-archiver"),
    ("rg", "edit-find"),
    ("grep", "edit-find"),
    ("fd", "edit-find"),
    ("find", "edit-find"),
    ("ast-grep", "edit-find"),
    ("sg", "edit-find"),
    ("scooter", "edit-find"),
    ("fzf", "edit-find"),
    ("zellij", "utilities-terminal"),
    ("tmux", "utilities-terminal"),
    ("screen", "utilities-terminal"),
    ("steam", "steam"),
    ("spotify", "spotify"),
];

const SCRIPT_ICONS: &[(&str, &str)] = &[
    (".nu", "system-run"),
    (".sh", "system-run"),
    (".py", "python"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramBrand {
    Nushell,
    Bash,
    Zsh,
    Neovim,
    Vim,
    Helix,
    ClaudeCode,
    Rust,
    NixOS,
    Git,
    Python,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramIcon {
    Brand(ProgramBrand),
    Theme(&'static str),
}

fn program_brand(program: &str) -> Option<ProgramBrand> {
    match program {
        "nu" | "nushell" => Some(ProgramBrand::Nushell),
        "bash" => Some(ProgramBrand::Bash),
        "zsh" => Some(ProgramBrand::Zsh),
        "nvim" | "neovim" => Some(ProgramBrand::Neovim),
        "vim" => Some(ProgramBrand::Vim),
        "hx" | "helix" => Some(ProgramBrand::Helix),
        "claude" => Some(ProgramBrand::ClaudeCode),
        "cargo" | "rustc" | "rustup" | "bacon" => Some(ProgramBrand::Rust),
        "nix" | "nh" | "nom" | "nixos-rebuild" | "home-manager" => Some(ProgramBrand::NixOS),
        "git" | "jj" | "lazygit" | "gitui" => Some(ProgramBrand::Git),
        "uv" | "ipython" | "pip" => Some(ProgramBrand::Python),
        python if python.starts_with("python") => Some(ProgramBrand::Python),
        _ => None,
    }
}

#[must_use]
pub fn theme_icon_name(program: &str) -> Option<&'static str> {
    CMD_ICONS
        .iter()
        .find(|(command, _)| *command == program)
        .or_else(|| {
            SCRIPT_ICONS
                .iter()
                .find(|(extension, _)| program.ends_with(*extension))
        })
        .map(|(_, icon_name)| *icon_name)
}

#[must_use]
pub fn program_icon(program: &str) -> Option<ProgramIcon> {
    match program_brand(program) {
        Some(brand) => Some(ProgramIcon::Brand(brand)),
        None => theme_icon_name(program).map(ProgramIcon::Theme),
    }
}

#[cfg(test)]
mod tests {
    use super::{ProgramBrand, ProgramIcon, program_icon};

    #[test]
    fn a_branded_program_wins_over_its_theme_icon() {
        assert_eq!(
            program_icon("nvim"),
            Some(ProgramIcon::Brand(ProgramBrand::Neovim))
        );
    }

    #[test]
    fn an_unbranded_program_uses_its_theme_icon() {
        assert_eq!(
            program_icon("yazi"),
            Some(ProgramIcon::Theme("system-file-manager"))
        );
        assert_eq!(
            program_icon("deploy.sh"),
            Some(ProgramIcon::Theme("system-run"))
        );
    }

    #[test]
    fn an_unknown_program_has_no_icon() {
        assert_eq!(program_icon("frobnicate"), None);
    }
}
