# Session startup

Outside home-manager, install the user service and enable it:

```bash
sottomano user-unit --executable "$(command -v sottomano)" \
  > ~/.config/systemd/user/sottomano.service
systemctl --user enable --now sottomano.service
```

The service starts with `graphical-session.target`. niri starts that target
itself; [sway](compositors/sway.md#start-with-the-session) and
[Hyprland](compositors/hyprland.md#start-with-the-session) need a line in their
config.
