# Session startup

Outside home-manager, install the user service and enable it:

```bash
sottomano user-unit --executable "$(command -v sottomano)" \
  > ~/.config/systemd/user/sottomano.service
systemctl --user enable --now sottomano.service
```

To let `sottomanoctl` and `notify-send` start a stopped shell, install the D-Bus
activation files for its bus names:

```bash
mkdir -p ~/.local/share/dbus-1/services
for bus_name in work.sottomano org.freedesktop.Notifications; do
  sottomano dbus-service --bus-name "$bus_name" \
    > ~/.local/share/dbus-1/services/"$bus_name".service
done
```

The service starts with `graphical-session.target`. niri starts that target
itself; [sway](compositors/sway.md#start-with-the-session) and
[Hyprland](compositors/hyprland.md#start-with-the-session) need a line in their
config.
