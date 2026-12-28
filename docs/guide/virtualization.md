# Virtualization

Bottom panel, right. One row per machine or container; groups for kinds this computer does not run stay hidden.

| Row control | Meaning |
|---|---|
| Switch | the shell can start and stop it; stopped guests are listed too |
| Stop square | the shell can stop it but not start it |
| Muted switch | it runs, but the shell cannot control it |

## QEMU machines

Machines of libvirt have a switch; machines with only a QMP socket have a stop square.

<!-- indicators:QEMU machines:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each virtual machine | Power off / Power on; right-click: Focus its window | Machine |

<!-- indicators:QEMU machines:end -->

## VirtualBox machines

<!-- indicators:VirtualBox machines:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each guest | press the guest's power button / start the machine | Status, Machine |

<!-- indicators:VirtualBox machines:end -->

## VMware machines

<!-- indicators:VMware machines:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each guest | shut the machine down | Status, Machine |

<!-- indicators:VMware machines:end -->

## microvm.nix guests

Guests of a `microvm@` service have a switch; guests with only a Cloud Hypervisor or Firecracker API socket have a stop square.

<!-- indicators:microvm.nix guests:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each guest | stop the microVM / start the microVM / press the guest's power button | Machine, Status |

<!-- indicators:microvm.nix guests:end -->

## Incus instances

<!-- indicators:Incus instances:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each instance | stop the instance / start the instance | Instance, Error |

<!-- indicators:Incus instances:end -->

## nspawn containers

<!-- indicators:nspawn containers:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each container | stop the container / start the container | Container |

<!-- indicators:nspawn containers:end -->

## LXC containers

<!-- indicators:LXC containers:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each guest | stop the container / start the container | Status, Container |

<!-- indicators:LXC containers:end -->

## Podman containers

<!-- indicators:Podman containers:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each container | stop the container / start the container | Container, Status, Error, Engine |

<!-- indicators:Podman containers:end -->

## Docker containers

<!-- indicators:Docker containers:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each container | stop the container / start the container | Container, Status, Error, Engine |

<!-- indicators:Docker containers:end -->

## Apptainer containers

<!-- indicators:Apptainer containers:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each guest | stop the container | Status, Instance |

<!-- indicators:Apptainer containers:end -->

## Waydroid

<!-- indicators:Waydroid:start -->

| Indicator | Press | Popup |
|---|---|---|
| Container | stop the Android container / start the Android container | Status |
| Session | stop the Android session / start the Android session | Status |

<!-- indicators:Waydroid:end -->

## Flatpak apps

<!-- indicators:Flatpak apps:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each guest | quit the app | Status, Sandbox |

<!-- indicators:Flatpak apps:end -->

## Memory limits

<!-- indicators:Memory limits:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each limited cgroup | watch it in systemd-cgtop | Memory |

<!-- indicators:Memory limits:end -->

## Permissions

| Group | Needs |
|---|---|
| microvm.nix guests, nspawn containers, Waydroid container | `programs.sottomano.containerControl.enable` and your user in `programs.sottomano.groups.containerControl` |
| Incus instances | your user in `incus-admin` or `lxd` |
| Podman and Docker containers | access to the engine's socket |
| LXC containers | a container your user may manage |

A press the guest's manager refuses is written to the shell's log, and the row keeps its state.

