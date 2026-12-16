# Companion programs

Settings in other programs that some widgets read, as a plain file and as Nix.

## kitty remote control

Lets the window list tell kitty windows of one process apart, and toasts focus
the kitty tab that sent them. In `~/.config/kitty/kitty.conf`:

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

Lets the virtual machines group show whether a VM is paused and power it off.
NixOS `run-*-vm` scripts pass `QEMU_OPTS` to QEMU:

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
bar's CPU weight, in `~/.config/systemd/user/niri.service.d/priority.conf`:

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

## gamepad-steer

Fills the game controller groups of the gaming menu and switches compositor
control. It runs as a systemd user service, holds the button mappings in
`~/.config/gamepad-steer/config.toml`, and needs write access to `/dev/uinput`.

home-manager, with the `gamepad-steer` flake's module imported:

```nix
services.gamepad-steer.enable = true;
```

## Firmware, power and power profiles

fwupd, UPower and a power-profiles daemon. On Ubuntu and Fedora
`sottomano setup` installs them. NixOS:

```nix
services.fwupd.enable = true;
services.upower.enable = true;
services.power-profiles-daemon.enable = true;
```

## Webcam auto-brightness with clight

The monitor group's auto-brightness switch drives
[clight](https://github.com/FedeDP/Clight). Run clight with only its backlight
module, because sottomano owns colour temperature and the idle timers. In `/etc/clight.conf` or `~/.config/clight.conf`:

```conf
gamma: { disabled = true; };
dimmer: { disabled = true; };
dpms: { disabled = true; };
keyboard: { disabled = true; };
screen: { disabled = true; };
```

clight needs geoclue for its location. Start it as a user service and hide its
desktop autostart entry, so only one copy runs.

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
