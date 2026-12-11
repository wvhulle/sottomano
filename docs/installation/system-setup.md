# System setup without NixOS

The [NixOS module](nix.md#system-module) enables the system pieces some widgets
read. Without it:

```bash
sottomano setup linux --print
sudo sottomano setup linux
```

`--print` shows every file and command first. On [Ubuntu](ubuntu.md#system-setup)
and [Fedora](fedora.md#system-setup) the distribution subcommand also installs
the runtime tools.

| Step | Gives | Leave out with |
|---|---|---|
| `drivetemp` module | SATA drive temperatures | |
| RAPL udev rule | CPU power reading. It makes the energy counters world-readable, which is the PLATYPUS side channel, so skip it on machines shared with untrusted users. | `--skip rapl` |
| X3D udev rule | switching the X3D cache or frequency preference, for the administrators group | |
| `amd_uncore` module and `kernel.perf_event_paranoid = 0` | L3 hit rates per chiplet | `--skip amd-uncore` |
| your user in `systemd-journal` | the system journal | `--skip journal` |

`sottomano runtime-tools --missing` lists the commands the widgets call that are
not on `PATH`, with the package that provides each. Tailscale and
[umbra](https://codeberg.org/wvhulle/umbra) come from their own repositories.
