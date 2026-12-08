# From source

Sottomano builds with cargo on a nightly toolchain, which
[rustup](https://rustup.rs) picks up from `rust-toolchain.toml` in the
checkout. The build headers it needs come from the distribution's package
manager: [Ubuntu](ubuntu.md#build-headers) or
[Fedora](fedora.md#build-headers).

```bash
git clone https://codeberg.org/wvhulle/sottomano && cd sottomano
cargo xtask fetch-icon-sets
cargo install --locked --path sottomano
```

The icon crates embed SVGs from three icon sets: phosphor, simple-icons and
weather-icons. `cargo xtask fetch-icon-sets` downloads them, at the versions and
hashes pinned in `icon-sets.toml`, into `target/icon-sets/`, where
`.cargo/config.toml` points `PHOSPHOR_SVG`, `SIMPLE_ICONS_SVG` and
`WEATHER_ICONS_SVG`. A Nix build and `nix develop` set the variables to the
same pinned sets themselves.

The linker is [wild](https://github.com/davidlattimore/wild), set in
`.cargo/config.toml`; install it with `cargo install --locked wild-linker`.

To compile in only your compositor, add
`--no-default-features --features niri,libvirt-domains` (or `sway`, `hyprland`)
to `cargo install`.

The widgets call distribution tools and D-Bus services when present and hide
what they cannot read; `sudo sottomano setup <distro>` installs them, as the
[distribution pages](ubuntu.md) show. The system pieces some widgets read need
the same command's [system setup steps](system-setup.md).