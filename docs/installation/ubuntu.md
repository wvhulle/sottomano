# Ubuntu

## Build headers

For building [from source](from-source.md):

```bash
sudo apt install build-essential pkg-config clang libclang-dev \
  libwayland-dev libxkbcommon-dev libgl-dev libvulkan-dev \
  libudev-dev libsystemd-dev libpipewire-0.3-dev libssl-dev
```

Add `libvirt-dev` for the `libvirt-domains` feature.

## System setup

Review what the setup would do, then run it:

```bash
sottomano setup ubuntu --print
sudo sottomano setup ubuntu
```

It installs the runtime tools and the [system pieces](system-setup.md) some
widgets read. `--skip` leaves steps out: `rapl`, `amd-uncore`, `journal`,
`runtime-tools`.

Tailscale comes from [its own repository](https://tailscale.com/download/linux).
VPNs show up when NetworkManager runs them through a plugin such as
`network-manager-openconnect` or `network-manager-openvpn`.
