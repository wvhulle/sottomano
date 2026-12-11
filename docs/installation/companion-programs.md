# Companion programs

Some widgets read from programs sottomano does not own: kitty, QEMU, niri,
fwupd, UPower, a power-profiles daemon and clight. Their settings live in your
own configuration, because they change how those programs behave for everything
else too. Each section below gives the setting, first as a plain file and then
as Nix.

## kitty remote control

The window list tells kitty OS windows sharing one `--single-instance` process
apart, and toasts focus the exact kitty tab that sent them, through kitty's
remote control socket. In `~/.config/kitty/kitty.conf`:

```conf
allow_remote_control socket-only
listen_on unix:${XDG_RUNTIME_DIR}/kitty.sock
```

home-manager:

```nix
programs.kitty.settings = {
  allow_remote_control = "socket-only";
  listen_on = "unix:$XDG_RUNTIME_DIR/kitty.sock";
};
```

## QEMU QMP socket

The virtual machines group shows whether a VM is paused and powers it off
through the VM's QMP socket. NixOS `run-*-vm` scripts pass `QEMU_OPTS` to QEMU,
so setting it in your session gives every VM you start a socket in its own
temporary directory:

```bash
export QEMU_OPTS="-qmp unix:qmp.sock,server=on,wait=off"
```

home-manager, for both login shells and systemd user services:

```nix
home.sessionVariables.QEMU_OPTS = "-qmp unix:qmp.sock,server=on,wait=off";
systemd.user.sessionVariables.QEMU_OPTS = "-qmp unix:qmp.sock,server=on,wait=off";
```

## niri CPU weight

The bar's frames reach the screen only through niri, so give niri at least the
bar's CPU weight. `~/.config/systemd/user/niri.service.d/priority.conf`, which
takes effect at the next login:

```ini
[Service]
CPUWeight=1000
```

home-manager:

```nix
xdg.configFile."systemd/user/niri.service.d/priority.conf".text = ''
  [Service]
  CPUWeight=1000
'';
```

## Firmware, power and power profiles

The firmware group reads fwupd, the battery and power groups read UPower, and
the power profile switch talks to a power-profiles daemon. On Ubuntu and Fedora
`sottomano setup` installs them; `sottomano runtime-tools` lists their bus
names. NixOS:

```nix
services.fwupd.enable = true;
services.upower.enable = true;
services.power-profiles-daemon.enable = true;
```

A host that uses tlp instead leaves `power-profiles-daemon` off; the power
profile switch then stays hidden.

## Webcam auto-brightness with clight

The monitor group's auto-brightness toggle and its backlight slider drive
[clight](https://github.com/FedeDP/Clight) over D-Bus. Run clight with only its
backlight module: sottomano owns colour temperature and the idle timers, so
clight's gamma, dimmer, DPMS, keyboard and screen modules must stay off or the
two fight over the screen. In `/etc/clight.conf` or `~/.config/clight.conf`:

```conf
gamma: { disabled = true; };
dimmer: { disabled = true; };
dpms: { disabled = true; };
keyboard: { disabled = true; };
screen: { disabled = true; };
```

clight needs a location for its day and night curve, which geoclue provides.
Start clight as a user service, and keep its desktop autostart entry from
starting a second copy.

NixOS:

```nix
{ lib, ... }:
{
  nixpkgs.overlays = [
    (_: prev: {
      clight = prev.clight.overrideAttrs (old: {
        postInstall = (old.postInstall or "") + ''
          sed -i 's|^Exec=.*|SystemdService=clight.service|' \
            $out/share/dbus-1/services/org.clight.clight.service
        '';
      });
    })
  ];

  services.clight = {
    enable = true;
    settings = {
      gamma.disabled = true;
      dimmer.disabled = true;
      dpms.disabled = true;
      keyboard.disabled = true;
      screen.disabled = true;
    };
  };

  systemd.user.services.clight.serviceConfig = {
    Type = "dbus";
    BusName = "org.clight.clight";
  };

  services.geoclue2.enable = true;
  location.provider = "geoclue2";

  environment.etc."xdg/autostart/clight.desktop".text = lib.generators.toINI { } {
    "Desktop Entry" = {
      Type = "Application";
      Name = "Clight";
      Hidden = true;
    };
  };
}
```

The overlay makes D-Bus activation start the systemd user service instead of a
bare clight process, so a toggle in the bar never starts a second instance.
