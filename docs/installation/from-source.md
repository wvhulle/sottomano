# From source

Sottomano builds with cargo on the nightly toolchain that
[rustup](https://rustup.rs) picks up from the checkout. Install the build
headers for [Ubuntu](ubuntu.md#build-headers) or
[Fedora](fedora.md#build-headers) and the
[wild](https://github.com/davidlattimore/wild) linker first.

```bash
cargo install --locked wild-linker
git clone https://codeberg.org/wvhulle/sottomano && cd sottomano
cargo xtask fetch-icon-sets
cargo install --locked --path sottomano
```

To compile in only your compositor, add
`--no-default-features --features niri` (or `sway`, `hyprland`) to
`cargo install`. To list and switch libvirt domains, add
`--features libvirt-domains`, which needs libvirt's headers.

Then run the [system setup](system-setup.md).
