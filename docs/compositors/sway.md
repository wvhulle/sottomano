# sway

Tested with [sway](https://swaywm.org) 1.12.

## Start with the session

sway does not start `graphical-session.target`, which the
[user service](../session.md) waits for. Start a target bound to it at the end
of your sway config:

```text
exec dbus-update-activation-environment --systemd WAYLAND_DISPLAY SWAYSOCK XDG_CURRENT_DESKTOP && systemctl --user start sway-session.target
```

with `~/.config/systemd/user/sway-session.target`:

```ini
[Unit]
BindsTo=graphical-session.target
Wants=graphical-session.target
After=graphical-session-pre.target
```

## Window styling rules

The window styling group writes `~/.config/sottomano/sway.conf` with the window
gaps. Include it in your sway config:

```bash
sottomano include-snippet sway >> ~/.config/sway/config
```

The home-manager module does this when `wayland.windowManager.sway.enable` is
set.

The same file binds Super+Ctrl+Space to the menu letters, which stay up while
Super+Ctrl is held.

## What sway does not offer

- Stock sway has no rounded window corners, blur or per-window border colours,
  so the window styling group only shows the gaps slider.
- There is no overview: pressing the active workspace does nothing.
- Workspaces cannot be reordered: dragging one in the bar reports that the
  compositor has no equivalent. Dragging a window onto another workspace moves
  it, but windows have no columns to reorder within a workspace.
- Toggling the overview, maximizing, centring and focusing the previous window
  from a gamepad report that sway has no equivalent.
