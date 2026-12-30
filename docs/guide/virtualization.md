# Virtualization

Bottom panel, right. One row per machine or container; groups for kinds this computer does not run stay hidden.

| Row control | Meaning |
|---|---|
| Switch | the shell can start and stop it; stopped guests are listed too |
| Stop square | the shell can stop it but not start it |
| Muted switch | it runs, but the shell cannot control it |

## QEMU machines

Machines of libvirt have a switch; machines with only a QMP socket have a stop square.

<!-- indicators:QEMU machines -->

## VirtualBox machines

<!-- indicators:VirtualBox machines -->

## VMware machines

<!-- indicators:VMware machines -->

## microvm.nix guests

Guests of a `microvm@` service have a switch; guests with only a Cloud Hypervisor or Firecracker API socket have a stop square.

<!-- indicators:microvm.nix guests -->

## Incus instances

<!-- indicators:Incus instances -->

## nspawn containers

<!-- indicators:nspawn containers -->

## LXC containers

<!-- indicators:LXC containers -->

## Podman containers

<!-- indicators:Podman containers -->

## Docker containers

<!-- indicators:Docker containers -->

## Apptainer containers

<!-- indicators:Apptainer containers -->

## Waydroid

<!-- indicators:Waydroid -->

## Flatpak apps

<!-- indicators:Flatpak apps -->

## Memory limits

<!-- indicators:Memory limits -->

## Permissions

| Group | Needs |
|---|---|
| microvm.nix guests, nspawn containers, Waydroid container | `programs.sottomano.containerControl.enable` and your user in `programs.sottomano.groups.containerControl` |
| Incus instances | your user in `incus-admin` or `lxd` |
| Podman and Docker containers | access to the engine's socket |
| LXC containers | a container your user may manage |

A press the guest's manager refuses is written to the shell's log, and the row keeps its state.

