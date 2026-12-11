# Installation

Sottomano runs on [niri](../compositors/niri.md), [sway](../compositors/sway.md)
and [Hyprland](../compositors/hyprland.md).

- [Nix](nix.md): the package, a home-manager module and a NixOS module.
- [From source](from-source.md) with cargo, on [Ubuntu](ubuntu.md) or
  [Fedora](fedora.md).
- [System setup without NixOS](system-setup.md): what the NixOS module would
  set up.
- [Companion programs](companion-programs.md): settings in other programs that
  some widgets read.
- [Session startup](../session.md) outside home-manager.

## Try it

With Nix and flakes enabled:

```bash
nix run git+https://codeberg.org/wvhulle/sottomano
```

Or from a checkout:

```bash
git clone https://codeberg.org/wvhulle/sottomano
cd sottomano
nix develop
cargo r
```
