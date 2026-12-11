# Session startup

Outside home-manager, write the user service the module installs to
`~/.config/systemd/user/sottomano.service`, naming the sottomano you installed:

```bash
sottomano user-unit --executable "$(command -v sottomano)" \
  > ~/.config/systemd/user/sottomano.service
```

then enable it:

```bash
systemctl --user enable --now sottomano.service
```

`session.slice` and the raised weight keep the bar responsive when apps load the
machine. The service starts with `graphical-session.target`. niri starts that
target itself; sway and Hyprland need a line in their config, as
[their pages](compositors/sway.md#start-with-the-session) show.

Next: [configuration](configuration.md).