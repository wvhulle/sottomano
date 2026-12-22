# Fedora

## Build headers

For building [from source](from-source.md):

```bash
sudo dnf install gcc pkgconf-pkg-config clang clang-devel \
  wayland-devel libxkbcommon-devel mesa-libGL-devel vulkan-loader-devel \
  systemd-devel pipewire-devel openssl-devel
```

Add `libvirt-devel` for the `libvirt-domains` feature.

## System setup

Review what the setup would do, then run it:

```bash
sottomano setup fedora --print
sudo sottomano setup fedora
```

It installs the runtime tools and the [system pieces](system-setup.md) some
widgets read. `--skip` leaves steps out: `rapl`, `amd-uncore`, `journal`,
`runtime-tools`.

Tailscale comes from [its own repository](https://tailscale.com/download/linux).
VPNs show up when NetworkManager runs them through a plugin such as
`NetworkManager-openconnect` or `NetworkManager-openvpn`.
