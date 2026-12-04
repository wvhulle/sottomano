use crate::glyph_icons::simple_icons::SimpleIcon;

#[must_use]
pub fn program_brand_icon(program_name: &str) -> Option<SimpleIcon> {
    match program_name {
        "nu" | "nushell" => Some(SimpleIcon::Nushell),
        "bash" => Some(SimpleIcon::GNUBash),
        "zsh" => Some(SimpleIcon::Zsh),
        "nvim" | "neovim" => Some(SimpleIcon::Neovim),
        "vim" => Some(SimpleIcon::Vim),
        "hx" | "helix" => Some(SimpleIcon::Helix),
        "claude" => Some(SimpleIcon::ClaudeCode),
        "cargo" | "rustc" | "rustup" | "bacon" => Some(SimpleIcon::Rust),
        "nix" | "nh" | "nom" | "nixos-rebuild" | "home-manager" => Some(SimpleIcon::NixOS),
        "git" | "jj" | "lazygit" | "gitui" => Some(SimpleIcon::Git),
        "uv" | "ipython" | "pip" => Some(SimpleIcon::Python),
        python if python.starts_with("python") => Some(SimpleIcon::Python),
        _ => None,
    }
}
