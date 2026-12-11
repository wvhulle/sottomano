# System setup without NixOS

The [NixOS module](nix.md#system-module) enables the system pieces some widgets
read. Without it, `sottomano setup` sets them up by hand:

```bash
sudo sottomano setup linux
```

`sottomano setup linux --print` shows every file it writes and every command it
runs first. The files come from `sottomano system-files <feature>`, the same
command the NixOS module builds its udev rules, polkit rules and units from, so
both install the same thing; `sottomano system-files --help` lists the
features. On Ubuntu and Fedora the [distribution
subcommands](ubuntu.md#system-setup) also install the runtime tools. What each
piece is for:

- A `drivetemp` module load at boot gives the SATA drive temperatures.
- A udev rule makes the RAPL energy counters world-readable for the CPU power
  reading, and hands the `amd_x3d_mode` sysfs file to the administrators group
  (`wheel` or `sudo`, auto-detected) so the bar can switch the X3D cache or
  frequency preference. The RAPL rule can be left out with `--skip rapl`; it is
  the PLATYPUS power side channel, so skip it on machines shared with
  untrusted users.
- The `amd_uncore` module load and `kernel.perf_event_paranoid = 0` (together
  the `amd-uncore` step) give the per-chiplet L3 hit rates; `--skip amd-uncore`
  leaves them out.
- Adding your user to `systemd-journal` (`--skip journal` leaves it out) lets
  the journal group read the system journal.

The runtime tools and D-Bus services the widgets call come from each
distribution's package manager. One list in the source,
[`sottomano/runtime-tools.toml`](https://codeberg.org/wvhulle/sottomano/src/branch/main/sottomano/runtime-tools.toml),
names each command, what it is for and its Nix, apt and dnf package; the Nix
package and the Ubuntu and Fedora setup subcommands all install from it.
`sottomano runtime-tools` prints each command and whether it is on `PATH`, and
`sottomano runtime-tools --missing` only the missing ones with the package that
provides them. Tailscale and umbra are not in the distribution repositories:
Tailscale comes from [its own repository](https://tailscale.com/download/linux)
and umbra from [its repository](https://codeberg.org/wvhulle/umbra).
