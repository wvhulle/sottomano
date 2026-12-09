use sottomano_app_integration::program_icons::ProgramBrand;

use crate::glyph_icons::simple_icons::SimpleIcon;

#[must_use]
pub fn brand_simple_icon(brand: ProgramBrand) -> SimpleIcon {
    match brand {
        ProgramBrand::Nushell => SimpleIcon::Nushell,
        ProgramBrand::Bash => SimpleIcon::GNUBash,
        ProgramBrand::Zsh => SimpleIcon::Zsh,
        ProgramBrand::Neovim => SimpleIcon::Neovim,
        ProgramBrand::Vim => SimpleIcon::Vim,
        ProgramBrand::Helix => SimpleIcon::Helix,
        ProgramBrand::ClaudeCode => SimpleIcon::ClaudeCode,
        ProgramBrand::Rust => SimpleIcon::Rust,
        ProgramBrand::NixOS => SimpleIcon::NixOS,
        ProgramBrand::Git => SimpleIcon::Git,
        ProgramBrand::Python => SimpleIcon::Python,
    }
}
